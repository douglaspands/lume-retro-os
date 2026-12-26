/* neogeo-pocket-core 1.1: the core loads a cartridge and runs it.
 *
 *   load_test <core>
 *
 * Run by tests/ngp/run_tests.sh. */
#include "frontend.h"

int main(int argc, char **argv)
{
	struct retro_system_av_info av;
	unsigned char *ram, before, *state;
	size_t size;

	if (argc != 2) {
		fprintf(stderr, "usage: load_test <core>\n");
		return 2;
	}
	if (!open_core(argv[1]))
		return 2;
	if (!load_cartridge()) {
		check(false, "the cartridge loads");
		return 1;
	}
	check(true, "the cartridge loads");
	core_get_system_av_info(&av);
	check(av.geometry.base_width == WIDTH && av.geometry.base_height == HEIGHT, "160x152");

	run(60);
	check(frames == 60 && audio_frames > 0, "60 frames with sound");
	check(wrong_pixels == 0, "the program paints the background");
	ram = core_get_memory_data(RETRO_MEMORY_SYSTEM_RAM);
	before = ram[COUNTER];
	run(1);
	check(ram[COUNTER] != before, "the program keeps running");

	size = core_serialize_size();
	state = malloc(size);
	check(size && core_serialize(state, size), "a save state is written");
	before = ram[COUNTER];
	run(1);
	check(core_unserialize(state, size) && ram[COUNTER] == before, "and it loads back");

	free(state);
	core_unload_game();
	core_deinit();
	return failures != 0;
}
