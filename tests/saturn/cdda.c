// Writes the audio tracks of a .chd as raw S16LE stereo files, trackNN.raw, for cdda.py to look
// for in the sound the emulator recorded. Built against libchdr:
//
//   gcc -o cdda cdda.c -I<libchdr>/include -L<build>/... -lchdr-static -lzstd -lz -lm
//   cdda <disc.chd> <output folder> [seconds of each track, default 60]
#include <libchdr/chd.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define UNIT 2448
#define SECTOR 2352

int main(int argc, char **argv) {
	chd_file *chd;
	char meta[256];
	unsigned length = 0;
	if (argc < 3) return fprintf(stderr, "usage: %s <disc.chd> <output folder> [seconds]\n", argv[0]), 2;
	const int limit = (argc > 3 ? atoi(argv[3]) : 60) * 75;
	chd_error error = chd_open(argv[1], CHD_OPEN_READ, NULL, &chd);
	if (error != CHDERR_NONE) return fprintf(stderr, "%s\n", chd_error_string(error)), 1;
	const int hunkbytes = chd_get_header(chd)->hunkbytes, per_hunk = hunkbytes / UNIT;
	unsigned char *hunk = malloc(hunkbytes);
	int start = 0, current = -1;
	for (int i = 0; chd_get_metadata(chd, CDROM_TRACK_METADATA2_TAG, i, meta, sizeof meta, &length, NULL, NULL) == CHDERR_NONE; i++) {
		int track = 0, frames = 0;
		char type[32] = "", name[512];
		sscanf(meta, "TRACK:%d TYPE:%31s SUBTYPE:%*s FRAMES:%d", &track, type, &frames);
		if (strcmp(type, "AUDIO") == 0) {
			snprintf(name, sizeof name, "%s/track%02d.raw", argv[2], track);
			FILE *out = fopen(name, "wb");
			if (!out) return perror(name), 1;
			for (int f = 0; f < frames && f < limit; f++) {
				const int sector = start + f;
				unsigned char *data;
				if (sector / per_hunk != current) {
					current = sector / per_hunk;
					if (chd_read(chd, current, hunk) != CHDERR_NONE) return fprintf(stderr, "bad hunk %d\n", current), 1;
				}
				data = hunk + sector % per_hunk * UNIT;
				// the samples are big endian in the image
				for (int b = 0; b < SECTOR; b += 2) {
					fputc(data[b + 1], out);
					fputc(data[b], out);
				}
			}
			fclose(out);
		}
		start += (frames + 3) / 4 * 4;   // the tracks are padded to 4 sectors
	}
	chd_close(chd);
	return 0;
}
