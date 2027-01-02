// LD_PRELOAD probe of the pad (controller-profiles 2.3): gives the Saturn emulator a virtual
// joystick like the persona of lume-input (its name, 4 axes, 17 buttons), presses its buttons one
// by one and writes the bytes of the emulated port that the game reads.
//
//   PAD_PORT    offset of PORTDATA1 in the program (nm), in hexadecimal
//   PAD_FIRST   the frame of the first button (default 60)
//   PAD_KEY     "F2:30": a key and its frame, for a save state
//
// Output, a line for each step: "PAD <rest|button N|stick> <the first 8 bytes of the port>".
#define _GNU_SOURCE
#include <SDL2/SDL.h>
#include <dlfcn.h>
#include <link.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define STEP 6		// frames a button is held, and frames of rest after it
#define BUTTONS 8	// the face and the shoulder buttons are the first ones

static SDL_Joystick *pad;

static int number(const char *name, int fallback) {
	const char *v = getenv(name);
	return v ? atoi(v) : fallback;
}

static int first_object(struct dl_phdr_info *info, size_t size, void *base) {
	(void)size;
	*(ElfW(Addr) *)base = info->dlpi_addr;	// the program itself comes first
	return 1;
}

static void port(const char *what, int n) {
	static const unsigned char *data;
	if (!data) {
		ElfW(Addr) base = 0;
		dl_iterate_phdr(first_object, &base);
		// PortData_struct: the offset, the size and then the bytes
		data = (const unsigned char *)base + strtoul(getenv("PAD_PORT"), NULL, 16) + 8;
	}
	fprintf(stderr, "PAD %s %d ", what, n);
	for (int i = 0; i < 8; i++) fprintf(stderr, "%02x", data[i]);
	fputc('\n', stderr);
}

int SDL_InitSubSystem(Uint32 flags) {
	static int (*real)(Uint32);
	int r;
	if (!real) real = (int (*)(Uint32))dlsym(RTLD_NEXT, "SDL_InitSubSystem");
	r = real(flags);
	if ((flags & SDL_INIT_JOYSTICK) && !pad) {
		SDL_VirtualJoystickDesc d;
		int index;
		memset(&d, 0, sizeof d);
		d.version = SDL_VIRTUAL_JOYSTICK_DESC_VERSION;
		d.type = SDL_JOYSTICK_TYPE_GAMECONTROLLER;
		d.naxes = 4;
		d.nbuttons = 17;
		d.name = "GO-Super Gamepad";
		index = SDL_JoystickAttachVirtualEx(&d);
		if (index < 0 || !(pad = SDL_JoystickOpen(index)))
			fprintf(stderr, "PAD FAILED %s\n", SDL_GetError());
	}
	return r;
}

// The emulator says nothing about a state it loads: "STATE <bytes read> <position> <size>" when it
// closes one it opened to read. A whole load ends at the end of the file with the memory read; a
// refused one reads the header only.
static FILE *state;
static size_t state_read;

FILE *fopen(const char *path, const char *mode) {
	static FILE *(*real)(const char *, const char *);
	FILE *f;
	if (!real) real = (FILE *(*)(const char *, const char *))dlsym(RTLD_NEXT, "fopen");
	f = real(path, mode);
	if (f && mode[0] == 'r' && strlen(path) > 4 && !strcmp(path + strlen(path) - 4, ".yss")) {
		state = f;
		state_read = 0;
	}
	return f;
}

size_t fread(void *to, size_t size, size_t n, FILE *f) {
	static size_t (*real)(void *, size_t, size_t, FILE *);
	size_t r;
	if (!real) real = (size_t (*)(void *, size_t, size_t, FILE *))dlsym(RTLD_NEXT, "fread");
	r = real(to, size, n, f);
	if (f == state) state_read += r * size;
	return r;
}

int fclose(FILE *f) {
	static int (*real)(FILE *);
	if (!real) real = (int (*)(FILE *))dlsym(RTLD_NEXT, "fclose");
	if (f && f == state) {
		const long at = ftell(f);
		fseek(f, 0, SEEK_END);
		fprintf(stderr, "STATE %zu %ld %ld\n", state_read, at, ftell(f));
		state = NULL;
	}
	return real(f);
}

static void key(SDL_Keycode sym, int down) {
	SDL_Event e;
	memset(&e, 0, sizeof e);
	e.type = down ? SDL_KEYDOWN : SDL_KEYUP;
	e.key.keysym.sym = sym;
	SDL_PushEvent(&e);
}

void SDL_GL_SwapWindow(SDL_Window *window) {
	static void (*real)(SDL_Window *);
	static int frame;
	const int first = number("PAD_FIRST", 60);
	const char *k = getenv("PAD_KEY");
	char name[16];
	int at;
	if (!real) real = (void (*)(SDL_Window *))dlsym(RTLD_NEXT, "SDL_GL_SwapWindow");
	frame++;
	if (k && sscanf(k, "%15[^:]:%d", name, &at) == 2) {
		if (frame == at) key(SDL_GetKeyFromName(name), 1);
		if (frame == at + 2) key(SDL_GetKeyFromName(name), 0);
	}
	at = frame - first;
	if (at == 0) port("rest", 0);
	if (at >= 0 && at < BUTTONS * 2 * STEP) {
		const int n = at / (2 * STEP), in = at % (2 * STEP);
		if (in == 0) SDL_JoystickSetVirtualButton(pad, n, 1);
		if (in == STEP - 1) port("button", n);
		if (in == STEP) SDL_JoystickSetVirtualButton(pad, n, 0);
	}
	at -= BUTTONS * 2 * STEP;
	if (at == 0) {
		port("rest", 1);
		SDL_JoystickSetVirtualAxis(pad, 0, 32767);
		SDL_JoystickSetVirtualAxis(pad, 1, -32768);
	}
	if (at == STEP) port("stick", 0);
	if (at == STEP + 1) {
		fprintf(stderr, "PAD end\n");
		_Exit(0);
	}
	real(window);
}
