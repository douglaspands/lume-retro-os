/*
 * texture_stream: a texture that gets the same part again and again shows the right picture
 * (lume-gpu-0007: lima makes such a texture linear and has to keep the rest of it).
 *
 *   texture_stream          every case; one line per picture: case, step, hash. Exit 1 on a wrong one.
 *   texture_stream time     the time of each upload of 640x480 in a 1024x1024 texture
 *   texture_stream draw     the time of a 640x480 screen drawn from it, with the smooth filter and a border
 *
 * No window: EGL without a surface, and the pictures are drawn to a texture and read back. With the
 * nearest filter each picture is compared with a copy kept by the CPU. The hashes, also of the linear
 * filter, are for texture_stream.py, which compares two runs (with and without LIMA_DEBUG=nostream).
 * The builder image has no GL headers, so the few names used are here.
 */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

typedef unsigned int GLenum, GLuint;
typedef int GLint, GLsizei;
typedef void *EGLDisplay, *EGLContext, *EGLConfig, *EGLSurface;

#define GL_TEXTURE_2D 0x0DE1
#define GL_FRAMEBUFFER 0x8D40
#define GL_COLOR_ATTACHMENT0 0x8CE0
#define GL_FRAMEBUFFER_COMPLETE 0x8CD5
#define GL_RGBA 0x1908
#define GL_RGB 0x1907
#define GL_LUMINANCE 0x1909
#define GL_UNSIGNED_BYTE 0x1401
#define GL_UNSIGNED_SHORT_5_6_5 0x8363
#define GL_UNSIGNED_SHORT_4_4_4_4 0x8033
#define GL_FLOAT 0x1406
#define GL_NEAREST 0x2600
#define GL_LINEAR 0x2601
#define GL_LINEAR_MIPMAP_NEAREST 0x2701
#define GL_CLAMP_TO_EDGE 0x812F

#define EGL_FUNCS(X) \
	X(EGLDisplay, eglGetPlatformDisplay, (GLenum, void *, const intptr_t *)) \
	X(unsigned, eglInitialize, (EGLDisplay, GLint *, GLint *)) \
	X(unsigned, eglBindAPI, (GLenum)) \
	X(unsigned, eglChooseConfig, (EGLDisplay, const GLint *, EGLConfig *, GLint, GLint *)) \
	X(EGLContext, eglCreateContext, (EGLDisplay, EGLConfig, EGLContext, const GLint *)) \
	X(unsigned, eglMakeCurrent, (EGLDisplay, EGLSurface, EGLSurface, EGLContext))
#define GL_FUNCS(X) \
	X(GLuint, glCreateShader, (GLenum)) \
	X(void, glShaderSource, (GLuint, GLsizei, const char *const *, const GLint *)) \
	X(void, glCompileShader, (GLuint)) \
	X(GLuint, glCreateProgram, (void)) \
	X(void, glAttachShader, (GLuint, GLuint)) \
	X(void, glBindAttribLocation, (GLuint, GLuint, const char *)) \
	X(void, glLinkProgram, (GLuint)) \
	X(void, glUseProgram, (GLuint)) \
	X(void, glEnableVertexAttribArray, (GLuint)) \
	X(void, glVertexAttribPointer, (GLuint, GLint, GLenum, unsigned char, GLsizei, const void *)) \
	X(void, glDrawArrays, (GLenum, GLint, GLsizei)) \
	X(void, glViewport, (GLint, GLint, GLsizei, GLsizei)) \
	X(void, glGenTextures, (GLsizei, GLuint *)) \
	X(void, glDeleteTextures, (GLsizei, const GLuint *)) \
	X(void, glBindTexture, (GLenum, GLuint)) \
	X(void, glTexParameteri, (GLenum, GLenum, GLint)) \
	X(void, glPixelStorei, (GLenum, GLint)) \
	X(void, glTexImage2D, (GLenum, GLint, GLint, GLsizei, GLsizei, GLint, GLenum, GLenum, const void *)) \
	X(void, glTexSubImage2D, (GLenum, GLint, GLint, GLint, GLsizei, GLsizei, GLenum, GLenum, const void *)) \
	X(void, glCopyTexSubImage2D, (GLenum, GLint, GLint, GLint, GLint, GLint, GLsizei, GLsizei)) \
	X(void, glGenerateMipmap, (GLenum)) \
	X(void, glGenFramebuffers, (GLsizei, GLuint *)) \
	X(void, glBindFramebuffer, (GLenum, GLuint)) \
	X(void, glFramebufferTexture2D, (GLenum, GLenum, GLenum, GLuint, GLint)) \
	X(GLenum, glCheckFramebufferStatus, (GLenum)) \
	X(void, glReadPixels, (GLint, GLint, GLsizei, GLsizei, GLenum, GLenum, void *)) \
	X(GLenum, glGetError, (void)) \
	X(void, glFinish, (void)) \
	X(void, glEnable, (GLenum)) \
	X(void, glDisable, (GLenum)) \
	X(void, glBlendFunc, (GLenum, GLenum)) \
	X(GLint, glGetUniformLocation, (GLuint, const char *)) \
	X(void, glUniform2f, (GLint, float, float)) \
	X(const char *, glGetString, (GLenum))
#define DECLARE(ret, name, args) static ret (*name) args;
EGL_FUNCS(DECLARE)
GL_FUNCS(DECLARE)

#define OUT 512

struct format {
	const char *name;
	GLenum format, type;
	int bytes, tolerance;
};
static const struct format formats[] = {
	{ "rgba", GL_RGBA, GL_UNSIGNED_BYTE, 4, 1 },
	{ "rgb565", GL_RGB, GL_UNSIGNED_SHORT_5_6_5, 2, 5 },
	{ "rgba4444", GL_RGBA, GL_UNSIGNED_SHORT_4_4_4_4, 2, 9 },
	{ "lum", GL_LUMINANCE, GL_UNSIGNED_BYTE, 1, 1 },
};

struct tex {
	GLuint id;
	const struct format *f;
	int w, h;
	int gpu_drew; /* its content went through the GPU: rounded twice when it is seen */
	uint8_t want[OUT * OUT * 4]; /* RGBA, what a reader must see */
};

static GLuint out_tex, out_fb, other_fb;
static int bad, pictures;
static const char *current;
static GLint part_at;
static uint8_t got[OUT * OUT * 4], raw[OUT * OUT * 4];

static void die(const char *what)
{
	fprintf(stderr, "texture_stream: %s\n", what);
	exit(2);
}

static uint32_t noise(uint32_t x, uint32_t y, uint32_t seed)
{
	uint32_t v = x * 374761393u + y * 668265263u + seed * 2246822519u;
	v = (v ^ (v >> 13)) * 1274126177u;
	return v ^ (v >> 16);
}

/* Fill raw with w x h pixels of a pattern and keep in want what they look like at x, y. */
static void paint(struct tex *t, int x, int y, int w, int h, uint32_t seed)
{
	for (int j = 0; j < h; j++)
		for (int i = 0; i < w; i++) {
			uint32_t v = noise(i, j, seed);
			uint8_t *p = t->want + ((y + j) * OUT + x + i) * 4;
			int at = j * w + i;
			if (t->f->format == GL_LUMINANCE) {
				raw[at] = v;
				p[0] = p[1] = p[2] = v;
				p[3] = 255;
			} else if (t->f->type == GL_UNSIGNED_BYTE) {
				memcpy(raw + at * 4, &v, 4);
				memcpy(p, raw + at * 4, 4);
			} else {
				uint16_t s = v;
				memcpy(raw + at * 2, &s, 2);
				if (t->f->type == GL_UNSIGNED_SHORT_5_6_5) {
					p[0] = (s >> 11) * 255 / 31;
					p[1] = ((s >> 5) & 63) * 255 / 63;
					p[2] = (s & 31) * 255 / 31;
					p[3] = 255;
				} else {
					p[0] = (s >> 12) * 17;
					p[1] = ((s >> 8) & 15) * 17;
					p[2] = ((s >> 4) & 15) * 17;
					p[3] = (s & 15) * 17;
				}
			}
		}
}

static void create(struct tex *t, const struct format *f, int w, int h, uint32_t seed)
{
	if (!t->id)
		glGenTextures(1, &t->id);
	t->f = f;
	t->gpu_drew = 0;
	t->w = w;
	t->h = h;
	paint(t, 0, 0, w, h, seed);
	glBindTexture(GL_TEXTURE_2D, t->id);
	glTexParameteri(GL_TEXTURE_2D, 0x2802, GL_CLAMP_TO_EDGE);
	glTexParameteri(GL_TEXTURE_2D, 0x2803, GL_CLAMP_TO_EDGE);
	glTexImage2D(GL_TEXTURE_2D, 0, f->format, w, h, 0, f->format, f->type, raw);
}

static void part(struct tex *t, int x, int y, int w, int h, uint32_t seed)
{
	paint(t, x, y, w, h, seed);
	glBindTexture(GL_TEXTURE_2D, t->id);
	glTexSubImage2D(GL_TEXTURE_2D, 0, x, y, w, h, t->f->format, t->f->type, raw);
}

/* Draw the whole texture over w x h points of the target bound now. */
static void draw(struct tex *t, int x, int y, int w, int h, GLint filter)
{
	glBindTexture(GL_TEXTURE_2D, t->id);
	glTexParameteri(GL_TEXTURE_2D, 0x2800, filter == GL_LINEAR_MIPMAP_NEAREST ? GL_LINEAR : filter);
	glTexParameteri(GL_TEXTURE_2D, 0x2801, filter);
	glViewport(x, y, w, h);
	glDrawArrays(5, 0, 4);
}

static void hash_line(int step, const char *what, int w, int h)
{
	uint64_t hash = 1469598103934665603u;
	glReadPixels(0, 0, w, h, GL_RGBA, GL_UNSIGNED_BYTE, got);
	for (int i = 0; i < w * h * 4; i++)
		hash = (hash ^ got[i]) * 1099511628211u;
	pictures++;
	printf("%s %d %s %016llx\n", current, step, what, (unsigned long long)hash);
	if (glGetError())
		die("GL error");
}

static void compare(struct tex *t, int step, int w, int h)
{
	int first = -1, count = 0, most = 0;
	/* the driver without lume-gpu-0007 gives the same 2 levels on the Mali-450 (2026-12-30) */
	int limit = t->gpu_drew && t->f->tolerance < 2 ? 2 : t->f->tolerance;
	for (int j = 0; j < h; j++)
		for (int i = 0; i < w; i++) {
			const uint8_t *a = got + (j * w + i) * 4, *b = t->want + (j * OUT + i) * 4;
			int d = 0;
			for (int c = 0; c < 4; c++)
				if (abs(a[c] - b[c]) > d)
					d = abs(a[c] - b[c]);
			if (d > most)
				most = d;
			if (d > limit && !count++)
				first = j * w + i;
		}
	if (!count)
		return;
	const uint8_t *a = got + first * 4, *b = t->want + (first / w * OUT + first % w) * 4;
	printf("WRONG %s %d: %d of %d points, by %d at most; first at %d,%d: %d,%d,%d,%d, expected %d,%d,%d,%d\n", current, step,
	       count, w * h, most, first % w, first / w, a[0], a[1], a[2], a[3], b[0], b[1], b[2], b[3]);
	bad++;
}

static void look(struct tex *t, int step)
{
	glBindFramebuffer(GL_FRAMEBUFFER, out_fb);
	draw(t, 0, 0, t->w, t->h, GL_NEAREST);
	hash_line(step, "nearest", t->w, t->h);
	compare(t, step, t->w, t->h);
	draw(t, 0, 0, OUT, OUT, GL_LINEAR);
	hash_line(step, "linear", OUT, OUT);
}

static void target(GLuint fb, GLuint tex)
{
	glBindFramebuffer(GL_FRAMEBUFFER, fb);
	glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, tex, 0);
	if (glCheckFramebufferStatus(GL_FRAMEBUFFER) != GL_FRAMEBUFFER_COMPLETE)
		die("the target is not complete");
}

static void start(struct tex *t, const char *name, const char *detail)
{
	static char text[64];
	if (t->id)
		glDeleteTextures(1, &t->id);
	t->id = 0;
	snprintf(text, sizeof text, "%s-%s", name, detail);
	current = text;
}

static void program(void)
{
	const char *vs = "attribute vec2 p; uniform vec2 part; varying vec2 t; void main() { t = p * part; gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0); }";
	const char *fs = "precision mediump float; varying vec2 t; uniform sampler2D s; void main() { gl_FragColor = texture2D(s, t); }";
	static const float quad[] = { 0, 0, 1, 0, 0, 1, 1, 1 };
	GLuint p = glCreateProgram(), v = glCreateShader(0x8B31), f = glCreateShader(0x8B30);
	glShaderSource(v, 1, &vs, NULL);
	glCompileShader(v);
	glShaderSource(f, 1, &fs, NULL);
	glCompileShader(f);
	glAttachShader(p, v);
	glAttachShader(p, f);
	glBindAttribLocation(p, 0, "p");
	glLinkProgram(p);
	glUseProgram(p);
	part_at = glGetUniformLocation(p, "part");
	glUniform2f(part_at, 1, 1);
	glEnableVertexAttribArray(0);
	glVertexAttribPointer(0, 2, GL_FLOAT, 0, 0, quad);
	glPixelStorei(0x0CF5, 1);
	glPixelStorei(0x0D05, 1);
	if (glGetError())
		die("GL error in the program");
}

static double now_ms(void)
{
	struct timespec t;
	clock_gettime(CLOCK_MONOTONIC, &t);
	return t.tv_sec * 1e3 + t.tv_nsec / 1e6;
}

static void times(void)
{
	static uint8_t big[1024 * 1024 * 4];
	GLuint id[4];
	glGenTextures(4, id);
	glBindFramebuffer(GL_FRAMEBUFFER, out_fb);
	for (int k = 0; k < 4; k++) {
		glBindTexture(GL_TEXTURE_2D, id[k]);
		glTexParameteri(GL_TEXTURE_2D, 0x2801, GL_NEAREST);
		glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, 1024, 1024, 0, GL_RGBA, GL_UNSIGNED_BYTE, big);
	}
	for (int i = 0; i < 48; i++) {
		memset(big, i, 640 * 480 * 4);
		glBindTexture(GL_TEXTURE_2D, id[i % 4]);
		glViewport(0, 0, OUT, OUT);
		glDrawArrays(5, 0, 4);
		glFinish();
		double t = now_ms();
		glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, 640, 480, GL_RGBA, GL_UNSIGNED_BYTE, big);
		glFinish();
		printf("upload %d: %.2f ms\n", i + 1, now_ms() - t);
	}
}

/* The screen of a game: its picture in a corner of a large texture, made larger with the smooth filter,
 * and art with alpha over the whole screen (worse than the real border, which is only the two bars). */
static void draws(void)
{
	static uint8_t big[1024 * 1024 * 4];
	static const int sizes[][2] = { { 256, 224 }, { 320, 240 }, { 704, 480 } };
	GLuint screen, game[2], art;
	for (unsigned i = 0; i < sizeof big; i++)
		big[i] = noise(i, 0, 1);
	glGenTextures(1, &screen);
	glBindTexture(GL_TEXTURE_2D, screen);
	glTexParameteri(GL_TEXTURE_2D, 0x2801, GL_NEAREST);
	glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, 640, 480, 0, GL_RGBA, GL_UNSIGNED_BYTE, big);
	/* the real screen is linear: whole writes make this one linear too, with any driver */
	for (int i = 0; i < 12; i++)
		glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, 640, 480, GL_RGBA, GL_UNSIGNED_BYTE, big);
	glGenTextures(2, game);
	glGenTextures(1, &art);
	for (int k = 0; k < 3; k++) {
		int side = k == 2 ? 0 : 1024;
		glBindTexture(GL_TEXTURE_2D, k == 2 ? art : game[k]);
		glTexParameteri(GL_TEXTURE_2D, 0x2800, GL_LINEAR);
		glTexParameteri(GL_TEXTURE_2D, 0x2801, GL_LINEAR);
		glTexParameteri(GL_TEXTURE_2D, 0x2802, GL_CLAMP_TO_EDGE);
		glTexParameteri(GL_TEXTURE_2D, 0x2803, GL_CLAMP_TO_EDGE);
		glTexImage2D(GL_TEXTURE_2D, 0, k == 1 ? GL_RGB : GL_RGBA, side ? side : 640, side ? side : 480, 0, k == 1 ? GL_RGB : GL_RGBA,
			     k == 1 ? GL_UNSIGNED_SHORT_5_6_5 : GL_UNSIGNED_BYTE, big);
	}
	target(other_fb, screen);
	glViewport(0, 0, 640, 480);
	glBlendFunc(0x0302, 0x0303);
	for (int round = 0; round < 2; round++)
		for (int k = 0; k < 2; k++)
			for (int s = 0; s < 3; s++)
				for (int border = 0; border < 2; border++) {
					double t = 0;
					for (int i = -20; i < 200; i++) {
						if (!i)
							t = now_ms();
						glBindTexture(GL_TEXTURE_2D, game[k]);
						glUniform2f(part_at, sizes[s][0] / 1024.0f, sizes[s][1] / 1024.0f);
						glDrawArrays(5, 0, 4);
						if (border) {
							glEnable(0x0BE2);
							glBindTexture(GL_TEXTURE_2D, art);
							glUniform2f(part_at, 1, 1);
							glDrawArrays(5, 0, 4);
							glDisable(0x0BE2);
						}
						glFinish();
					}
					printf("draw %s %dx%d%s: %.3f ms\n", k ? "rgb565" : "rgba", sizes[s][0], sizes[s][1],
					       border ? " and border" : "", (now_ms() - t) / 200);
				}
	if (glGetError())
		die("GL error in the draws");
}

int main(int argc, char **argv)
{
	static struct tex t, u;
	static const int sizes[][4] = { /* texture, part */
		{ 512, 512, 320, 240 }, { 256, 256, 160, 144 }, { 512, 256, 512, 224 }, { 300, 200, 161, 143 }, { 128, 128, 40, 40 },
	};
	void *egl = dlopen("libEGL.so.1", RTLD_NOW), *gl = dlopen("libGLESv2.so.2", RTLD_NOW);
	if (!egl || !gl)
		die("no EGL or GLES library");
#define LOAD_EGL(ret, name, args) if (!(name = (ret (*) args)dlsym(egl, #name))) die(#name);
#define LOAD_GL(ret, name, args) if (!(name = (ret (*) args)dlsym(gl, #name))) die(#name);
	EGL_FUNCS(LOAD_EGL)
	GL_FUNCS(LOAD_GL)

	static const GLint cfg_attr[] = { 0x3040, 4, 0x3033, 0, 0x3038 }, ctx_attr[] = { 0x3098, 2, 0x3038 };
	EGLConfig cfg;
	GLint n = 0;
	EGLDisplay dpy = eglGetPlatformDisplay(0x31DD, NULL, NULL);
	if (!dpy || !eglInitialize(dpy, NULL, NULL) || !eglBindAPI(0x30A0) ||
	    !eglChooseConfig(dpy, cfg_attr, &cfg, 1, &n) || n < 1)
		die("no EGL without a surface");
	EGLContext one = eglCreateContext(dpy, cfg, NULL, ctx_attr), two = eglCreateContext(dpy, cfg, one, ctx_attr);
	if (!one || !two || !eglMakeCurrent(dpy, NULL, NULL, one))
		die("no context");
	program();
	fprintf(stderr, "driver: %s\n", glGetString(0x1F01));
	glGenTextures(1, &out_tex);
	glBindTexture(GL_TEXTURE_2D, out_tex);
	glTexParameteri(GL_TEXTURE_2D, 0x2801, GL_NEAREST);
	glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, OUT, OUT, 0, GL_RGBA, GL_UNSIGNED_BYTE, NULL);
	glGenFramebuffers(1, &out_fb);
	glGenFramebuffers(1, &other_fb);
	target(out_fb, out_tex);

	if (argc > 1 && !strcmp(argv[1], "time")) {
		times();
		return 0;
	}

	if (argc > 1 && !strcmp(argv[1], "draw")) {
		draws();
		return 0;
	}

	/* the same corner again and again, then other parts and the whole of a texture already changed */
	for (unsigned f = 0; f < sizeof formats / sizeof *formats; f++)
		for (unsigned s = 0; s < sizeof sizes / sizeof *sizes; s++) {
			char detail[40];
			const int *z = sizes[s];
			snprintf(detail, sizeof detail, "%s-%dx%d-%dx%d", formats[f].name, z[0], z[1], z[2], z[3]);
			start(&t, "corner", detail);
			create(&t, formats + f, z[0], z[1], 1);
			for (int i = 0; i < 12; i++) {
				part(&t, 0, 0, z[2], z[3], 100 + i);
				look(&t, i);
			}
			part(&t, 17, 9, 33, 21, 200);
			look(&t, 12);
			part(&t, z[0] - 7, z[1] - 5, 7, 5, 201);
			look(&t, 13);
			part(&t, 0, 0, z[0], z[1], 202);
			look(&t, 14);
		}

	/* two sizes in turns, in blocks, and a new format in the same name after the change */
	start(&t, "sizes", "turns");
	create(&t, formats, 512, 512, 2);
	for (int i = 0; i < 20; i++) {
		part(&t, 0, 0, i & 1 ? 320 : 256, i & 1 ? 240 : 224, 300 + i);
		look(&t, i);
	}
	for (int i = 20; i < 48; i++) {
		int big = i >= 25 && i < 35;
		part(&t, 0, 0, big ? 400 : 256, big ? 300 : 192, 300 + i);
		look(&t, i);
	}
	start(&t, "format", "new");
	for (int k = 0; k < 4; k++) {
		create(&t, formats + k, k & 1 ? 256 : 512, 256, 3 + k);
		for (int i = 0; i < 10; i++) {
			part(&t, 0, 0, 200, 150, 400 + k * 20 + i);
			look(&t, k * 20 + i);
		}
	}

	/* the picture before is still being drawn when the next part arrives */
	start(&t, "busy", "cells");
	create(&t, formats, 128, 128, 4);
	for (int k = 0; k < 2; k++) {
		static uint8_t cells[16][128 * 128 * 4];
		glBindFramebuffer(GL_FRAMEBUFFER, out_fb);
		for (int i = 0; i < 16; i++) {
			part(&t, 0, 0, 100, 90, 500 + k * 16 + i);
			for (int j = 0; j < 128; j++)
				memcpy(cells[i] + j * 128 * 4, t.want + j * OUT * 4, 128 * 4);
			draw(&t, i % 4 * 128, i / 4 * 128, 128, 128, GL_NEAREST);
		}
		hash_line(k, "nearest", OUT, OUT);
		for (int i = 0; i < 16 * 128 * 128; i++) {
			int c = i >> 14, x = i & 127, y = (i >> 7) & 127;
			const uint8_t *a = got + ((c / 4 * 128 + y) * OUT + c % 4 * 128 + x) * 4, *b = cells[c] + (y * 128 + x) * 4;
			if (abs(a[0] - b[0]) > 1 || abs(a[1] - b[1]) > 1 || abs(a[2] - b[2]) > 1 || abs(a[3] - b[3]) > 1) {
				printf("WRONG %s cell %d of round %d at %d,%d\n", current, c, k, x, y);
				bad++;
				break;
			}
		}
	}

	/* drawn to by the GPU before the parts, and after the change */
	start(&u, "source", "x");
	create(&u, formats, 256, 256, 5);
	start(&t, "target", "before");
	create(&t, formats, 256, 256, 6);
	target(other_fb, t.id);
	draw(&u, 0, 0, 256, 256, GL_NEAREST);
	memcpy(t.want, u.want, sizeof t.want);
	t.gpu_drew = 1;
	for (int i = 0; i < 12; i++) {
		part(&t, 0, 0, 160, 144, 600 + i);
		look(&t, i);
	}
	start(&t, "target", "after");
	create(&t, formats, 256, 256, 7);
	for (int i = 0; i < 12; i++) {
		part(&t, 0, 0, 160, 144, 620 + i);
		look(&t, i);
	}
	target(other_fb, t.id);
	draw(&u, 0, 0, 256, 256, GL_NEAREST);
	memcpy(t.want, u.want, sizeof t.want);
	t.gpu_drew = 1;
	look(&t, 12);
	part(&t, 0, 0, 160, 144, 640);
	look(&t, 13);
	/* a copy made by the GPU into the texture already changed */
	target(other_fb, u.id);
	glBindTexture(GL_TEXTURE_2D, t.id);
	glCopyTexSubImage2D(GL_TEXTURE_2D, 0, 32, 48, 0, 0, 100, 80);
	for (int j = 0; j < 80; j++)
		memcpy(t.want + ((48 + j) * OUT + 32) * 4, u.want + j * OUT * 4, 100 * 4);
	look(&t, 14);

	/* mipmaps: the parts go to level 0 */
	start(&t, "mipmap", "level0");
	create(&t, formats, 256, 256, 8);
	glGenerateMipmap(GL_TEXTURE_2D);
	for (int i = 0; i < 12; i++) {
		part(&t, 0, 0, 160, 144, 700 + i);
		look(&t, i);
		glBindTexture(GL_TEXTURE_2D, t.id);
		glGenerateMipmap(GL_TEXTURE_2D);
		draw(&t, 0, 0, 100, 100, GL_LINEAR_MIPMAP_NEAREST);
		hash_line(i, "mipmap", 100, 100);
	}

	/* a second context looks at the texture and keeps it bound while the first one writes */
	for (int first = 0; first < 2; first++) {
		start(&t, "contexts", first ? "from-the-start" : "late");
		create(&t, formats, 256, 256, 9 + first);
		glFinish();
		for (int i = 0; i < 14; i++) {
			part(&t, 0, 0, 160, 144, 800 + first * 20 + i);
			look(&t, i);
			glFinish();
			if (!first && i < 10)
				continue;
			static GLuint fb2, tex2;
			if (!eglMakeCurrent(dpy, NULL, NULL, two))
				die("no second context");
			if (!fb2) {
				program();
				glGenTextures(1, &tex2);
				glBindTexture(GL_TEXTURE_2D, tex2);
				glTexParameteri(GL_TEXTURE_2D, 0x2801, GL_NEAREST);
				glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, OUT, OUT, 0, GL_RGBA, GL_UNSIGNED_BYTE, NULL);
				glGenFramebuffers(1, &fb2);
				target(fb2, tex2);
			}
			draw(&t, 0, 0, t.w, t.h, GL_NEAREST);
			hash_line(i, "second", t.w, t.h);
			compare(&t, i, t.w, t.h);
			glFinish();
			if (!eglMakeCurrent(dpy, NULL, NULL, one))
				die("no first context");
		}
	}

	fprintf(stderr, "%d pictures, %d wrong\n", pictures, bad);
	return bad ? 1 : 0;
}
