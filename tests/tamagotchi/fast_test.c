/* The fast loop of cpu_run_for (lume_fast.h, 0002-lume-keep-the-pet.patch) against cpu_step, on programs made by
 * the test: registers, memory, timers, interrupts, ticks and sound are the same after each piece.
 *   fast_test                 the random programs
 *   fast_test PROGRAM HOURS   a real one, and how long it takes */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include "cpu.c"

static void *m(u32_t n) { return malloc(n); }
static void f(void *p) { free(p); }
static void h(void) {}
static bool_t en(log_level_t l) { (void)l; return 0; }
static void lg(log_level_t l, char *b, ...) { (void)l; (void)b; }
static void su(timestamp_t t) { (void)t; }
static timestamp_t ts(void) { return 0; }
static hal_t hal = {.malloc = m, .free = f, .halt = h, .is_log_enabled = en, .log = lg, .sleep_until = su, .get_timestamp = ts};
hal_t *g_hal = &hal;
static unsigned buzz;
void hw_set_lcd_pin(u8_t a, u8_t b, u8_t c) { (void)a; (void)b; (void)c; }
void hw_set_lcd_icon(u8_t a, u8_t b) { (void)a; (void)b; }
void hw_set_buzzer_freq(u4_t a) { buzz = buzz * 31 + a; }
void hw_enable_buzzer(bool_t a) { buzz = buzz * 31 + a + 7; }

static u12_t prog[8192];

static unsigned long hash(void)
{
	unsigned long v = 1469598103934665603ul;
	u8_t mem[4096] = {0};
	if (catching_up)
		flat_store();
	for (int i = 0; i < 4096; i++) mem[i] = GET_MEMORY(memory, i);
#define H(o) for (size_t k = 0; k < sizeof(o); k++) v = (v ^ ((unsigned char *)&(o))[k]) * 1099511628211ul
	H(pc); H(a); H(b); H(x); H(y); H(np); H(sp); H(flags); H(call_depth); H(tick_counter); H(cpu_halted); H(cpu_frequency);
	H(scaled_cycle_accumulator);
	H(clk_timer_2hz_timestamp); H(clk_timer_4hz_timestamp); H(clk_timer_8hz_timestamp); H(clk_timer_16hz_timestamp);
	H(clk_timer_32hz_timestamp); H(clk_timer_64hz_timestamp); H(clk_timer_128hz_timestamp); H(clk_timer_256hz_timestamp);
	H(prog_timer_timestamp); H(prog_timer_enabled); H(prog_timer_data); H(prog_timer_rld); H(previous_cycles); H(mem); H(buzz);
	for (int i = 0; i < INT_SLOT_NUM; i++) { H(interrupts[i].factor_flag_reg); H(interrupts[i].mask_reg); H(interrupts[i].triggered); }
	return v;
}

static void start(int fast)
{
	cpu_catch_up(0);
	cpu_init(prog, NULL, 1000000);
	cpu_set_speed(0);
	previous_cycles = 0; timers_at = 0; buzz = 0;
	cpu_catch_up(fast);
}

/* pieces of so many ticks, the same for both */
static int compare(int pieces, unsigned seed, unsigned longest)
{
	static unsigned long was[4096];
	static u32_t done[4096];
	int i, stopped = 0;
	start(0); srand(seed);
	for (i = 0; i < pieces; i++) {
		u32_t ticks = 1 + rand() % longest;
		done[i] = cpu_run_for(ticks); was[i] = hash();
	}
	start(1); srand(seed);
	for (i = 0; i < pieces; i++) {
		u32_t ticks = 1 + rand() % longest, n = cpu_run_for(ticks);
		if (n != done[i] || hash() != was[i]) { printf("DIFFERENT, program %u, piece %d: %u and %u ticks\n", seed, i, done[i], n); return 1; }
		stopped += n < ticks;
	}
	return stopped ? 2 : 0;
}

static unsigned long results_used(void)
{
	unsigned long n = 0;
	for (int i = 0; i < RESULTS; i++) n += results[i].shape != 0;
	return n;
}

static double now(void)
{
	struct timespec t;
	clock_gettime(CLOCK_MONOTONIC, &t);
	return t.tv_sec + t.tv_nsec / 1e9;
}

static int real(const char *path, int hours)
{
	unsigned char raw[16384];
	FILE *o = fopen(path, "rb");
	size_t n = o ? fread(raw, 1, sizeof(raw), o) : 0;
	for (size_t i = 0; i < n / 2; i++)
		prog[i] = raw[2 * i + 1] | (raw[2 * i] & 0xF) << 8;
	int r = compare(100, 1, 32768 * 36 * hours * 2);
	printf("%s a real program, about %d hours in 100 pieces\n", r ? "FAIL" : "ok  ", hours);
	start(1);
	for (int k = 0; k < 4; k++) {
		double t = now();
		for (int i = 0; i < 360; i++) cpu_run_for(327680);
		printf("an hour in %.3f s, %lu stretches written down\n", now() - t, results_used());
	}
	return r;
}

int main(int argc, char **argv)
{
	int bad = 0, stopped = 0, programs = argc > 1 ? atoi(argv[1]) : 600;
	unsigned long used = 0;

	if (argc > 2)
		return real(argv[1], atoi(argv[2]));

	/* programs made of any instructions: they jump around for ever, or stop */
	for (int s = 1; s <= programs; s++) {
		srand(s);
		for (int i = 0; i < 8192; i++)
			do
				prog[i] = rand() % 4 ? ops[rand() % OP_NONE].code | (rand() & 0xF) : rand() & 0xFFF;
			while (op_lookup_table[prog[i]] == OP_NONE || (s % 3 && op_lookup_table[prog[i]] == 14));
		if (s % 2) {
			/* and with interrupts from the first moment */
			static const u12_t setup[] = {0xE0F, 0xE8F ^ 0x00F, 0xE80 | 0, 0xB12, 0xE2F, 0xB26, 0xE22, 0xB78, 0xE23, 0xF48};
			/* LD A,F; LD XP,A; LD XP,A; X=12: masks of the program timer; X=26: reload 2; X=78: on; EI */
			memcpy(&prog[0x100], setup, sizeof(setup));
			prog[0x101] = 0xE80;
		}
		int r = compare(30, s, s % 5 ? 60000 : 400);
		bad |= r == 1;
		stopped += r == 2;
		used += results_used();
	}
	/* and one that comes to a word that is no instruction */
	prog[0x100] = 0xFFB;
	prog[0x101] = 0xFFD;
	stopped += compare(3, 1, 60000) == 2;
	bad |= op_lookup_table[0xFFD] != OP_NONE || !stopped || used < 1000;
	printf("%s the fast loop leaves the same state as cpu_step: %d random programs, %lu stretches written down\n", bad ? "FAIL" : "ok  ", programs, used);
	return bad;
}
