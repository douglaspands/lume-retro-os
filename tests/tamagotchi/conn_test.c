/* The fast loop of the Connection (lume_conn.h, 0002-lume-keep-the-pet.patch) against run_to, the one of
 * upstream, on programs made by the test: the whole state of the console (registers, memory, interrupts,
 * timers, EEPROM, the clock) is the same after each piece.
 *   conn_test                 the random programs
 *   conn_test PROGRAM HOURS   a real one, and how long it takes */
#include "conn.c"

#define SIZE (512 * 1024)

static uint8_t program[SIZE];
static cn_state_t was[4096];

static double now_s(void)
{
	struct timespec t;
	clock_gettime(CLOCK_MONOTONIC, &t);
	return t.tv_sec + t.tv_nsec / 1e9;
}

/* the same pieces and buttons for both; the number of the first that differs, or -1 */
static int compare(const cn_state_t *from, int pieces, unsigned seed, uint64_t longest)
{
	for (int fast = 0; fast < 2; fast++) {
		st[0] = *from;
		tmr_t0[0] = tmr_val[0] = 0; /* not part of the state */
		tmr_on[0] = 0;
		srand(seed);
		for (int i = 0; i < pieces; i++) {
			uint64_t end = st[0].now + 1 + ((uint64_t)rand() << 20 ^ (uint64_t)rand()) % longest;
			cn_set_buttons(rand() % 4 ? 0 : rand() & 7);
			if (fast)
				run_fast(end);
			else
				run_to(end);
			if (!fast)
				was[i] = st[0];
			else if (memcmp(&was[i], &st[0], sizeof(st[0]))) {
				printf("DIFFERENT, program %u, piece %d: pc %04X and %04X, time %llu and %llu\n", seed, i, was[i].cpu.pc, st[0].cpu.pc,
				       (unsigned long long)was[i].now, (unsigned long long)st[0].now);
				return i;
			}
		}
	}
	return -1;
}

static int real(const char *path, int hours)
{
	FILE *f = fopen(path, "rb");
	static cn_state_t from;
	int bad;
	if (!f || fread(program, 1, SIZE, f) != SIZE || !cn_init(program, SIZE))
		return 1;
	fclose(f);
	run_to(CN_FCPU * 3ull);
	from = st[0];
	/* a player who presses everything */
	bad = compare(&from, 3000, 1, CN_FCPU / 3) >= 0;
	from = was[2999];
	bad |= compare(&from, 200, 2, CN_FCPU * 36ull * (unsigned)hours) >= 0;
	printf("%s a real program, 8 minutes of buttons and about %d hours\n", bad ? "FAIL" : "ok  ", hours);
	for (int fast = 0; fast < 2; fast++) {
		double t = now_s();
		st[0] = from;
		cn_set_buttons(0);
		(fast ? run_fast : run_to)(from.now + 3600ull * CN_FCPU);
		printf("an hour in %.3f s, %s\n", now_s() - t, fast ? "the fast loop" : "the one of upstream");
	}
	return bad;
}

int main(int argc, char **argv)
{
	int programs = argc > 1 ? atoi(argv[1]) : 400, bad = 0;
	static cn_state_t from;
	unsigned long waits = 0, interrupts = 0, banks = 0;

	if (argc > 2)
		return real(argv[1], atoi(argv[2]));
	for (int n = 1; n <= programs; n++) {
		srand((unsigned)n);
		for (int i = 0; i < SIZE; i++)
			program[i] = (uint8_t)rand();
		/* registers, the zero page and waiting loops are common in a real one */
		for (int i = 0; i + 8 < SIZE; i += 1 + rand() % 24) {
			switch (rand() % 6) {
			case 0: program[i] = 0x85; program[i + 1] = rand() & 0x3F; break;
			case 1: program[i] = 0xA5; program[i + 1] = rand() & 0x3F; break;
			case 2: program[i] = 0xA9; program[i + 2] = 0x85; program[i + 3] = (uint8_t)(rand() % 3); break;
			case 3: program[i] = 0x58; break;
			case 4:
				/* LDA #0, STA zp, CLI, LDA zp, BEQ to it */
				memcpy(program + i, (uint8_t[]){0xA9, 0x00, 0x85, 0x55, 0x58, 0xA5, 0x55, 0xF0}, 8);
				program[i + 8] = 0xFC;
				break;
			default: program[i] = 0xE6; program[i + 1] = 0x55; break;
			}
		}
		/* the reset, the interrupts: they count, answer the console and go back */
		memcpy(program + 0x4000, (uint8_t[]){0x78, 0xD8, 0xA9, 0x2C, 0x85, 0x01, 0xA9, 0x82, 0x85, 0x38, 0x58}, 11);
		memcpy(program + 0x4100, (uint8_t[]){0x48, 0xA5, 0x01, 0x85, 0x02, 0xE6, 0x55, 0xE6, 0x00, 0x68, 0x40}, 11);
		memcpy(program + 0x7FFA, (uint8_t[]){0x00, 0xC1, 0x00, 0xC0, 0x00, 0xC1}, 6);
		if (!cn_init(program, SIZE)) {
			puts("FAIL the program of the test does not start");
			return 1;
		}
		from = st[0];
		bad |= compare(&from, 60, (unsigned)n, n % 4 ? CN_FCPU / 20 : 50) >= 0;
		for (int i = 1; i < 60; i++) {
			interrupts += was[i].next64 != was[i - 1].next64;
			banks += was[i].bank != was[i - 1].bank;
		}
		run.m = &st[0];
		run_map();
		if (st[0].cpu.pc >= 0xC000)
			waits += idle_loop() != 0;
	}
	bad |= !interrupts || !banks || !waits;
	printf("%s the fast loop of the Connection leaves the same state as the one of upstream: %d random programs (%lu at a waiting loop at the end)\n",
	       bad ? "FAIL" : "ok  ", programs, waits);
	return bad;
}
