/* The fast loop of cpu_run_for (0002-lume-catch-up-fast.patch) against cpu_step, on programs made by
 * the test: registers, memory, timers, interrupts, ticks and sound are the same after each piece. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "tamalib/cpu.c"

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
#define H(o) for (size_t k = 0; k < sizeof(o); k++) v = (v ^ ((unsigned char *)&(o))[k]) * 1099511628211ul
	H(pc); H(a); H(b); H(x); H(y); H(np); H(sp); H(flags); H(call_depth); H(tick_counter); H(clk_timer_timestamp);
	H(prog_timer_timestamp); H(prog_timer_enabled); H(prog_timer_data); H(prog_timer_rld); H(previous_cycles); H(memory); H(buzz);
	for (int i = 0; i < INT_SLOT_NUM; i++) { H(interrupts[i].factor_flag_reg); H(interrupts[i].mask_reg); H(interrupts[i].triggered); }
	return v;
}

static void start(void)
{
	previous_cycles = 0; tick_counter = 0; clk_timer_timestamp = prog_timer_timestamp = 0; prog_timer_enabled = 0;
	prog_timer_data = prog_timer_rld = 0; call_depth = 0; x = y = a = b = sp = 0; flags = 0; buzz = 0;
	memset(memory, 0, sizeof(memory));
	for (int i = 0; i < INT_SLOT_NUM; i++) interrupts[i].factor_flag_reg = interrupts[i].mask_reg = interrupts[i].triggered = 0;
	cpu_init(prog, NULL, 1000000);
	cpu_catch_up(1);
}

/* pieces of so many ticks, the same for both */
static int compare(int pieces, unsigned seed)
{
	static unsigned long was[4096];
	static u32_t done[4096];
	int i, stopped = 0;
	start(); srand(seed);
	for (i = 0; i < pieces; i++) {
		u32_t ticks = 1 + rand() % 60000, from = tick_counter;
		while (tick_counter - from < ticks && !step()) {}
		done[i] = tick_counter - from; was[i] = hash();
	}
	start(); srand(seed);
	for (i = 0; i < pieces; i++) {
		u32_t ticks = 1 + rand() % 60000, n = cpu_run_for(ticks);
		if (n != done[i] || hash() != was[i]) { printf("DIFFERENT at piece %d: %u and %u ticks\n", i, done[i], n); return 1; }
		stopped += n < ticks;
	}
	return stopped ? 2 : 0;
}

int main(void)
{
	int bad = 0, stopped = 0;

	/* programs made of any instructions: they jump around for ever, or stop on a halt */
	cpu_init(prog, NULL, 1000000);
	for (int s = 1; s <= 200; s++) {
		srand(s);
		for (int i = 0; i < 8192; i++)
			do
				prog[i] = rand() % 4 ? ops[rand() % OPS_NUM].code | (rand() & 0xF) : rand() & 0xFFF;
			while (op_of[prog[i]] == OPS_NUM);
		int r = compare(30, s);
		bad |= r == 1;
		stopped += r == 2;
	}
	/* and one that comes to a word that is no instruction */
	prog[0x100] = 0xFFB;
	prog[0x101] = 0xFFD;
	stopped += compare(3, 1) == 2;
	bad |= op_of[0xFFD] != OPS_NUM || !stopped;
	printf("%s the fast loop leaves the same state as cpu_step: 200 random programs\n", bad ? "FAIL" : "ok  ");
	return bad;
}
