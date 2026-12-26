/* msx-core 5.2: the code of a game in the key map (0011-lume-key-map.patch) is the one of
 * lume-core. The values come from an implementation apart from both; the ones of linkfit.rs
 * (lume/lume-core, a_game_is_its_bytes_alone_or_in_a_zip) use the same contents.
 *
 *   keys_code_test <work dir>
 *
 * lume_keys.c is included, for its statics: no core runs here. */
#include "lume_keys.c"

static int failures, checks;
static const char *work;

static const char *put(const char *name, const void *data, size_t size)
{
	static char path[600];
	FILE *f;

	snprintf(path, sizeof(path), "%s/%s", work, name);
	f = fopen(path, "wb");
	if (!f || fwrite(data, 1, size, f) != size || fclose(f)) {
		perror(path);
		exit(2);
	}
	return path;
}

/* sha1 NULL: none, for a list of many disks */
static void expect(const char *what, const char *path, const char *code, const char *sha1)
{
	bool known;

	lume_keys_close();
	known = game_code(path);
	checks++;
	if (known != (code != NULL) || (code && strcmp(keys.code, code))) {
		printf("FAIL %s: code %s, want %s\n", what, known ? keys.code : "none", code ? code : "none");
		failures++;
	}
	if (!code)
		return;
	is_this_game("sha1:");
	checks++;
	if (strcmp(keys.sha1, sha1 ? sha1 : "")) {
		printf("FAIL %s: sha1 %s, want %s\n", what, keys.sha1, sha1 ? sha1 : "none");
		failures++;
	}
}

#define PUT(name, text) put(name, text, strlen(text))
#define DIGITS "f7c3bc1d808e04732adf679965ccc34ca7ae3441"
#define ONE "fe05bcdcdc4928012781a5f1a2a77cbb5398e106"

int main(int argc, char **argv)
{
	static unsigned char big[200000];
	char absolute[1300];
	size_t n;

	if (argc != 2)
		return 2;
	work = argv[1];
	for (n = 0; n < sizeof(big); n++)
		big[n] = n * 7 % 251;
	expect("a game", PUT("a.rom", "123456789"), "cbf43926-9", DIGITS);
	expect("another name", PUT("other name.MX2", "123456789"), "cbf43926-9", DIGITS);
	expect("an empty file", PUT("empty.rom", ""), "00000000-0", "da39a3ee5e6b4b0d3255bfef95601890afd80709");
	expect("more than one block", put("big.rom", big, sizeof(big)), "20eefa01-200000",
	       "659fec6e05b1683ed5833de9dec9c4797a558d1b");
	expect("no file", "/none/none.rom", NULL, NULL);
	PUT("1.dsk", "one");
	PUT("2.dsk", "two");
	expect("a list", PUT("a.m3u", "#EXTM3U\r\n1.dsk\r\n\r\n2.dsk\r\n"), "1184499f08b308a8", NULL);
	expect("a list, plain", PUT("b.M3U", "1.dsk\n  # comment\n 2.dsk "), "1184499f08b308a8", NULL);
	expect("another order", PUT("c.m3u", "2.dsk\n1.dsk"), "7677f958213ea742", NULL);
	expect("a list of one", PUT("e.m3u", "1.dsk\n"), "7a6c86f1-3", ONE);
	snprintf(absolute, sizeof(absolute), "%s/1.dsk\n%s/2.dsk\n", work, work);
	expect("whole paths", PUT("g.m3u", absolute), "1184499f08b308a8", NULL);
	expect("a missing disk", PUT("d.m3u", "1.dsk\nmissing.dsk"), NULL, NULL);
	expect("an empty list", PUT("f.m3u", "#only a comment\n"), NULL, NULL);
	printf("codes: %d checks, %d failure(s)\n", checks, failures);
	return failures != 0;
}
