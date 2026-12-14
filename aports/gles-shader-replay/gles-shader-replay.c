/*
 * gles-shader-replay: compile and link shader_test files on the console's own GLES driver, so
 * Mesa's persistent shader cache (MESA_SHADER_CACHE_DIR, lume-gpu task 4.12) already holds
 * them when a game asks for them (Lume Retro OS, lume-gpu D14, task 4.13). Test package: never
 * in an image (aports/gles-shader-replay, _lume_test_only=1).
 *
 *   gles-shader-replay [-c MAJOR.MINOR] FILE.shader_test...
 *
 * One line per file on stdout, "ok|unsupported|failed <file name>[: reason]", then
 * "replay: N ok, M unsupported, K failed". Exit 0 when none failed, 1 when one failed, 2 on a
 * usage error or without a display.
 *
 * The files are the normalized corpus of lume_tool.gpu_corpus (normalize_shader_test): a
 * [require] section ("GLSL ES >= x.yy", optional "SSO ENABLED") and one "[<stage> shader]"
 * section per stage, no comments. Each file gets an OpenGL ES context of the lowest version
 * its GLSL ES version needs (-c raises that for every file); a version the driver does not
 * give (GLSL ES 3.00 on the Mali-400) is "unsupported", not a failure.
 *
 * Mesa writes a shader to its disk cache when the driver compiles it. The drivers compile the
 * default variant at link time with their precompile option (LIMA_DEBUG=precompile,
 * PAN_MESA_DEBUG=precompile), which the job script of lume_tool.gpu_precompile sets; the
 * variants a draw state asks for are still compiled in the game. The writes are queued on
 * Mesa's cache thread: the contexts and the display are always torn down before the exit, so
 * the queue is drained (disk_cache_destroy) and no entry is cut half written.
 *
 * The display is EGL's surfaceless platform (a render node): the interface keeps the screen
 * and no window is made.
 */
#include <EGL/egl.h>
#include <EGL/eglext.h>
#include <GLES3/gl31.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifndef EGL_PLATFORM_SURFACELESS_MESA
#define EGL_PLATFORM_SURFACELESS_MESA 0x31DD
#endif
#ifndef EGL_NO_CONFIG_KHR
#define EGL_NO_CONFIG_KHR ((EGLConfig)0)
#endif
#ifndef GL_GEOMETRY_SHADER
#define GL_GEOMETRY_SHADER 0x8DD9
#endif
#ifndef GL_TESS_CONTROL_SHADER
#define GL_TESS_CONTROL_SHADER 0x8E88
#endif
#ifndef GL_TESS_EVALUATION_SHADER
#define GL_TESS_EVALUATION_SHADER 0x8E87
#endif

#define MAX_STAGES 6

/* the OpenGL ES versions a context is made for: 2.0, 3.0, 3.1, 3.2 */
static const int versions[][2] = {{2, 0}, {3, 0}, {3, 1}, {3, 2}};
#define N_VERSIONS (int)(sizeof(versions) / sizeof(versions[0]))

static const struct {
	const char *section;
	GLenum type;
} stage_sections[] = {
	{"vertex shader", GL_VERTEX_SHADER},
	{"tessellation control shader", GL_TESS_CONTROL_SHADER},
	{"tessellation evaluation shader", GL_TESS_EVALUATION_SHADER},
	{"geometry shader", GL_GEOMETRY_SHADER},
	{"fragment shader", GL_FRAGMENT_SHADER},
	{"compute shader", GL_COMPUTE_SHADER},
};
#define N_SECTIONS (int)(sizeof(stage_sections) / sizeof(stage_sections[0]))

struct shader_test {
	int glsl;         /* GLSL ES version x 100 (100, 300, 310, 320) */
	int sso;          /* SSO ENABLED: one separable program per stage */
	int n;            /* stages */
	GLenum type[MAX_STAGES];
	char *source[MAX_STAGES];
};

static EGLDisplay dpy = EGL_NO_DISPLAY;
static EGLContext ctx[N_VERSIONS];
static int ctx_tried[N_VERSIONS];

static char *read_file(const char *path)
{
	FILE *f = fopen(path, "rb");
	char *buf = NULL;
	long size;

	if (!f)
		return NULL;
	if (fseek(f, 0, SEEK_END) == 0 && (size = ftell(f)) >= 0 && fseek(f, 0, SEEK_SET) == 0) {
		buf = malloc((size_t)size + 1);
		if (buf && fread(buf, 1, (size_t)size, f) != (size_t)size) {
			free(buf);
			buf = NULL;
		}
		if (buf)
			buf[size] = '\0';
	}
	fclose(f);
	return buf;
}

static void free_test(struct shader_test *t)
{
	for (int i = 0; i < t->n; i++)
		free(t->source[i]);
	t->n = 0;
}

/* Parse the normalized shader_test in `text` (modified in place). 0 on success, else a
 * static reason. */
static const char *parse(char *text, struct shader_test *t)
{
	char *line, *next;
	int cur = -1;           /* stage index being read, -1: none, -2: [require] */
	size_t len[MAX_STAGES] = {0};

	memset(t, 0, sizeof(*t));
	t->glsl = 100;
	for (line = text; line && *line; line = next) {
		next = strchr(line, '\n');
		if (next)
			*next++ = '\0';
		if (line[0] == '[') {
			char *end = strrchr(line, ']');
			int found = 0;

			if (!end)
				return "bad section line";
			*end = '\0';
			if (strcmp(line + 1, "require") == 0) {
				cur = -2;
				continue;
			}
			for (int s = 0; s < N_SECTIONS; s++) {
				if (strcmp(line + 1, stage_sections[s].section) == 0) {
					if (t->n == MAX_STAGES)
						return "too many stages";
					t->type[t->n] = stage_sections[s].type;
					t->source[t->n] = calloc(1, 1);
					if (!t->source[t->n])
						return "out of memory";
					cur = t->n++;
					found = 1;
					break;
				}
			}
			if (!found)
				return "unknown section";
			continue;
		}
		if (cur == -2) {
			int major, minor;

			if (sscanf(line, "GLSL ES >= %d.%d", &major, &minor) == 2)
				t->glsl = major * 100 + minor;
			else if (strcmp(line, "SSO ENABLED") == 0)
				t->sso = 1;
		} else if (cur >= 0) {
			size_t add = strlen(line);
			char *grown = realloc(t->source[cur], len[cur] + add + 2);

			if (!grown)
				return "out of memory";
			memcpy(grown + len[cur], line, add);
			grown[len[cur] + add] = '\n';
			grown[len[cur] + add + 1] = '\0';
			len[cur] += add + 1;
			t->source[cur] = grown;
		} else if (line[0]) {
			return "text before the first section";
		}
	}
	return t->n ? NULL : "no shader section";
}

/* index in `versions` of the lowest context for a GLSL ES version */
static int version_for(int glsl)
{
	if (glsl >= 320)
		return 3;
	if (glsl >= 310)
		return 2;
	if (glsl >= 300)
		return 1;
	return 0;
}

static int make_current(int v)
{
	if (!ctx_tried[v]) {
		const EGLint attrs[] = {
			EGL_CONTEXT_MAJOR_VERSION_KHR, versions[v][0],
			EGL_CONTEXT_MINOR_VERSION_KHR, versions[v][1],
			EGL_NONE,
		};
		ctx_tried[v] = 1;
		ctx[v] = eglCreateContext(dpy, EGL_NO_CONFIG_KHR, EGL_NO_CONTEXT, attrs);
	}
	if (ctx[v] == EGL_NO_CONTEXT)
		return 0;
	return eglMakeCurrent(dpy, EGL_NO_SURFACE, EGL_NO_SURFACE, ctx[v]) == EGL_TRUE;
}

static void log_info(const char *name, GLuint obj, int program)
{
	char msg[512] = "";

	if (program)
		glGetProgramInfoLog(obj, sizeof(msg), NULL, msg);
	else
		glGetShaderInfoLog(obj, sizeof(msg), NULL, msg);
	msg[strcspn(msg, "\n")] = '\0';
	fprintf(stderr, "%s: %s\n", name, msg);
}

/* compile and link one test in the current context; NULL when it linked */
static const char *compile(const char *name, const struct shader_test *t)
{
	GLint ok = 0;

	if (t->sso) {
		for (int i = 0; i < t->n; i++) {
			const char *src = t->source[i];
			GLuint prog = glCreateShaderProgramv(t->type[i], 1, &src);

			if (!prog)
				return "glCreateShaderProgramv";
			glGetProgramiv(prog, GL_LINK_STATUS, &ok);
			if (!ok)
				log_info(name, prog, 1);
			glDeleteProgram(prog);
			if (!ok)
				return "link";
		}
		return NULL;
	}
	GLuint prog = glCreateProgram();
	GLuint sh[MAX_STAGES] = {0};
	const char *why = NULL;

	for (int i = 0; i < t->n && !why; i++) {
		const char *src = t->source[i];

		sh[i] = glCreateShader(t->type[i]);
		if (!sh[i]) {
			why = "stage not supported by the context";
			break;
		}
		glShaderSource(sh[i], 1, &src, NULL);
		glCompileShader(sh[i]);
		glGetShaderiv(sh[i], GL_COMPILE_STATUS, &ok);
		if (!ok) {
			log_info(name, sh[i], 0);
			why = "compile";
			break;
		}
		glAttachShader(prog, sh[i]);
	}
	if (!why) {
		glLinkProgram(prog);
		glGetProgramiv(prog, GL_LINK_STATUS, &ok);
		if (!ok) {
			log_info(name, prog, 1);
			why = "link";
		}
	}
	for (int i = 0; i < t->n; i++)
		if (sh[i])
			glDeleteShader(sh[i]);
	glDeleteProgram(prog);
	return why;
}

static const char *base_name(const char *path)
{
	const char *slash = strrchr(path, '/');

	return slash ? slash + 1 : path;
}

static void teardown(void)
{
	if (dpy == EGL_NO_DISPLAY)
		return;
	eglMakeCurrent(dpy, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT);
	for (int v = 0; v < N_VERSIONS; v++)
		if (ctx[v] != EGL_NO_CONTEXT)
			eglDestroyContext(dpy, ctx[v]);
	/* the screen goes with the display: Mesa drains its cache queue there */
	eglTerminate(dpy);
	eglReleaseThread();
	dpy = EGL_NO_DISPLAY;
}

int main(int argc, char **argv)
{
	int first = 1, min_v = 0, n_ok = 0, n_unsup = 0, n_fail = 0;

	if (argc > 2 && strcmp(argv[1], "-c") == 0) {
		int major, minor, found = -1;

		if (sscanf(argv[2], "%d.%d", &major, &minor) == 2)
			for (int v = 0; v < N_VERSIONS; v++)
				if (versions[v][0] == major && versions[v][1] == minor)
					found = v;
		if (found < 0) {
			fprintf(stderr, "gles-shader-replay: -c takes 2.0, 3.0, 3.1 or 3.2\n");
			return 2;
		}
		min_v = found;
		first = 3;
	}
	if (first >= argc) {
		fprintf(stderr, "usage: gles-shader-replay [-c MAJOR.MINOR] FILE.shader_test...\n");
		return 2;
	}
	PFNEGLGETPLATFORMDISPLAYEXTPROC get_platform_display =
		(PFNEGLGETPLATFORMDISPLAYEXTPROC)eglGetProcAddress("eglGetPlatformDisplayEXT");
	if (get_platform_display)
		dpy = get_platform_display(EGL_PLATFORM_SURFACELESS_MESA, EGL_DEFAULT_DISPLAY, NULL);
	if (dpy == EGL_NO_DISPLAY)
		dpy = eglGetDisplay(EGL_DEFAULT_DISPLAY);
	if (dpy == EGL_NO_DISPLAY || !eglInitialize(dpy, NULL, NULL) ||
	    !eglBindAPI(EGL_OPENGL_ES_API)) {
		fprintf(stderr, "gles-shader-replay: no EGL display (0x%x)\n", eglGetError());
		teardown();
		return 2;
	}
	for (int v = 0; v < N_VERSIONS; v++)
		ctx[v] = EGL_NO_CONTEXT;
	for (int a = first; a < argc; a++) {
		const char *name = base_name(argv[a]);
		char *text = read_file(argv[a]);
		struct shader_test t;
		const char *why;
		int v;

		if (!text) {
			printf("failed %s: unreadable\n", name);
			n_fail++;
			continue;
		}
		why = parse(text, &t);
		free(text);
		if (why) {
			printf("failed %s: %s\n", name, why);
			n_fail++;
			free_test(&t);
			continue;
		}
		v = version_for(t.glsl);
		if (v < min_v)
			v = min_v;
		if (t.sso && v < 2)
			v = 2;  /* separable programs are OpenGL ES 3.1 */
		if (!make_current(v)) {
			printf("unsupported %s: no OpenGL ES %d.%d context\n", name, versions[v][0],
			       versions[v][1]);
			n_unsup++;
		} else if ((why = compile(name, &t))) {
			printf("failed %s: %s\n", name, why);
			n_fail++;
		} else {
			printf("ok %s\n", name);
			n_ok++;
		}
		fflush(stdout);
		free_test(&t);
	}
	teardown();
	printf("replay: %d ok, %d unsupported, %d failed\n", n_ok, n_unsup, n_fail);
	return n_fail ? 1 : 0;
}
