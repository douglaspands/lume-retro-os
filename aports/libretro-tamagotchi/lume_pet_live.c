/*
 * lume-pet-live: the pets live the time away while the player is in the menu.
 *
 *   lume-pet-live CORE.so SAVES_DIR ROMS_DIR
 *
 * Every game of ROMS_DIR that has a save in SAVES_DIR/<name of ROMS_DIR> is opened in the core
 * without a screen, lives what the console's clock says it owes (lume_keep.h in the core) and is
 * saved. The launcher starts it, at the lowest priority. SIGTERM ends it at once, with what was
 * lived so far in the save; the core sends it too, when the game is opened meanwhile: the lock
 * file ($LUME_PET_LOCK) holds the pid, and is held while a save may be written.
 *
 * This program is free software: you can redistribute it and/or modify it under the terms of the
 * GNU General Public License version 3.
 */
#include <libretro.h>

#include <dirent.h>
#include <dlfcn.h>
#include <fcntl.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/file.h>
#include <sys/resource.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>

#define LOCK      "/run/user/1000/lume/pet.lock"
#define SLICE_US  50000 /* and it looks for the SIGTERM */
#define ROM_MAX   (64 << 20)

static volatile sig_atomic_t ended;
static char saves[1024];

static void on_term(int sig)
{
	(void)sig;
	ended = 1;
}

static bool environment(unsigned cmd, void *data)
{
	if (cmd == RETRO_ENVIRONMENT_GET_SAVE_DIRECTORY) {
		*(const char **)data = saves;
		return true;
	}
	return cmd == RETRO_ENVIRONMENT_SET_PIXEL_FORMAT;
}
static void no_video(const void *d, unsigned w, unsigned h, size_t p) { (void)d; (void)w; (void)h; (void)p; }
static size_t no_audio(const int16_t *d, size_t n) { (void)d; return n; }
static void no_poll(void) {}
static int16_t no_input(unsigned p, unsigned d, unsigned i, unsigned id) { (void)p; (void)d; (void)i; (void)id; return 0; }

/* The models that need it are the ones with these saves. */
static int has_save(const char *rom)
{
	static const char *const kinds[] = { "tama", "tgo", "cnv" };
	char path[2048], name[256];
	char *dot;
	unsigned i;

	snprintf(name, sizeof(name), "%s", rom);
	dot = strrchr(name, '.');
	if (dot)
		*dot = 0;
	for (i = 0; i < sizeof(kinds) / sizeof(*kinds); i++) {
		snprintf(path, sizeof(path), "%s/%s.%s", saves, name, kinds[i]);
		if (!access(path, F_OK))
			return 1;
	}
	return 0;
}

static void *read_rom(const char *path, size_t *size)
{
	struct stat st;
	void *data = NULL;
	FILE *f = fopen(path, "rb");

	if (!f)
		return NULL;
	if (!fstat(fileno(f), &st) && S_ISREG(st.st_mode) && st.st_size > 0 && st.st_size <= ROM_MAX
			&& (data = malloc((size_t)st.st_size)) != NULL) {
		*size = (size_t)st.st_size;
		if (fread(data, 1, *size, f) != *size) {
			free(data);
			data = NULL;
		}
	}
	fclose(f);
	return data;
}

int main(int argc, char **argv)
{
	const char *lock = getenv("LUME_PET_LOCK"), *base;
	struct sigaction act = { .sa_handler = on_term };
	struct dirent *e;
	void *so;
	DIR *dir;
	int fd;
	char pid[16];

	if (argc != 4) {
		fprintf(stderr, "usage: lume-pet-live CORE.so SAVES_DIR ROMS_DIR\n");
		return 2;
	}
	base = strrchr(argv[3], '/');
	snprintf(saves, sizeof(saves), "%s/%s", argv[2], base ? base + 1 : argv[3]);
	if (access(saves, F_OK) || !(dir = opendir(argv[3])))
		return 0; /* no pet */

	sigaction(SIGTERM, &act, NULL);
	fd = open(lock ? lock : LOCK, O_RDWR | O_CREAT | O_CLOEXEC, 0644);
	if (fd < 0 || flock(fd, LOCK_EX | LOCK_NB)) {
		fprintf(stderr, "[pet-live] another one is running, or there is no place for the lock\n");
		return 1;
	}
	snprintf(pid, sizeof(pid), "%d\n", (int)getpid());
	if (ftruncate(fd, 0) || pwrite(fd, pid, strlen(pid), 0) < 0)
		return 1;
	setpriority(PRIO_PROCESS, 0, 19);
	setenv("LUME_PET_LIVE", "1", 1);

	so = dlopen(argv[1], RTLD_NOW | RTLD_LOCAL);
	if (!so) {
		fprintf(stderr, "[pet-live] %s\n", dlerror());
		return 1;
	}
#define FN(ret, name, ...) ret (*name)(__VA_ARGS__) = (ret (*)(__VA_ARGS__))dlsym(so, "retro_" #name); \
	if (!name) { fprintf(stderr, "[pet-live] no retro_" #name " in the core\n"); return 1; }
	FN(void, set_environment, retro_environment_t)
	FN(void, set_video_refresh, retro_video_refresh_t)
	FN(void, set_audio_sample_batch, retro_audio_sample_batch_t)
	FN(void, set_input_poll, retro_input_poll_t)
	FN(void, set_input_state, retro_input_state_t)
	FN(void, init, void)
	FN(void, deinit, void)
	FN(bool, load_game, const struct retro_game_info *)
	FN(void, unload_game, void)
	FN(int64_t, tama_live, int64_t)

	while (!ended && (e = readdir(dir))) {
		char path[2048];
		struct retro_game_info info = { 0 };
		struct timespec a, b;
		int64_t left = 0;
		int did = 0;
		void *data;

		if (e->d_name[0] == '.' || !has_save(e->d_name))
			continue;
		snprintf(path, sizeof(path), "%s/%s", argv[3], e->d_name);
		data = read_rom(path, &info.size);
		if (!data)
			continue;
		info.path = path;
		info.data = data;
		clock_gettime(CLOCK_MONOTONIC, &a);
		set_environment(environment);
		set_video_refresh(no_video);
		set_audio_sample_batch(no_audio);
		set_input_poll(no_poll);
		set_input_state(no_input);
		init();
		if (load_game(&info)) {
			while (!ended && (left = tama_live(SLICE_US)) > 0)
				did = 1;
			unload_game();
		}
		deinit();
		free(data);
		clock_gettime(CLOCK_MONOTONIC, &b);
		if (did || left)
			fprintf(stderr, "[pet-live] %s in %d ms, %lld s left\n", left ? "stopped" : "a pet is on time",
				(int)((b.tv_sec - a.tv_sec) * 1000 + (b.tv_nsec - a.tv_nsec) / 1000000), (long long)left);
	}
	closedir(dir);
	return 0;
}
