/*
 * Host test of the buttons of the GA36: ga36mb-gamepad-keys.h, taken from kernel/patches/0006,
 * run over taps whose contact bounces. For each interval between readings it prints how many
 * taps were lost or doubled and how late a press is seen; "before" is the driver without the
 * hold, read every 30 ms. Run by tests/integration/test_gamepad_keys.py in the cross container.
 */
#include <stdio.h>
#include <stdlib.h>
#include "ga36mb-gamepad-keys.h"

#define MS 1000000ULL
#define TAPS 20000

static int failures;

#define CHECK(cond) do { if (!(cond)) { printf("FAIL line %d: %s\n", __LINE__, #cond); failures++; } } while (0)

static u64 seed = 12345;

static u64 below(u64 n)	/* repeatable numbers */
{
	seed = seed * 6364136223846793005ULL + 1442695040888963407ULL;
	return (seed >> 33) % n;
}

struct result {
	int lost, doubled;
	double late, worst, shortest;
};

/* TAPS taps of @tap_ns, the contact bouncing for @bounce_ns after it closes and after it opens. */
static struct result play(u64 every_ns, u64 tap_ns, u64 bounce_ns, bool with_hold)
{
	struct result r = { 0, 0, 0, 0, 1e9 };
	u64 hold = 0, t = 1000 * MS, down_at = 0;
	bool was = false;

	for (int i = 0; i < TAPS; i++) {
		u64 press = t + 60 * MS + below(40 * MS), release = press + tap_ns;
		u64 end = release + 60 * MS;
		int presses = 0;

		for (; t < end; t += every_ns) {
			bool now = t >= press && t < release;

			if ((t >= press && t < press + bounce_ns) || (t >= release && t < release + bounce_ns))
				now = below(2);
			if (with_hold ? !gp_key_changes(&hold, was, now, t) : was == now)
				continue;
			was = now;
			if (now) {
				double late = (double)(t - press) / MS;

				if (!presses++) {
					r.late += late;
					r.worst = late > r.worst ? late : r.worst;
				}
				down_at = t;
			} else if ((double)(t - down_at) / MS < r.shortest) {
				r.shortest = (double)(t - down_at) / MS;
			}
		}
		r.lost += !presses;
		r.doubled += presses > 1;
	}
	r.late /= TAPS - r.lost ? TAPS - r.lost : 1;
	return r;
}

int main(void)
{
	static const u64 every[] = { 8, 10, 16 }, taps[] = { 10, 16, 20, 30, 50, 100 };
	u64 hold = 0;

	/* the first change is reported at once, the next ones wait for the hold, equal is nothing */
	CHECK(!gp_key_changes(&hold, false, false, 1) && hold == 0);
	CHECK(gp_key_changes(&hold, false, true, 100 * MS));
	CHECK(!gp_key_changes(&hold, true, false, 100 * MS + GP_KEY_HOLD_NS - 1));
	CHECK(!gp_key_changes(&hold, true, true, 200 * MS));
	CHECK(gp_key_changes(&hold, true, false, 100 * MS + GP_KEY_HOLD_NS));

	printf("%-14s %6s %6s %8s %8s %8s %8s\n", "every", "tap", "bounce", "lost %", "double %", "late ms", "worst");
	for (int b = 0; b <= 12; b += 4) {
		for (unsigned int k = 0; k < sizeof(taps) / sizeof(*taps); k++) {
			struct result o = play(30 * MS, taps[k] * MS, b * MS, false);

			printf("before, 30 ms  %4d ms %3d ms %8.2f %8.2f %8.1f %8.1f\n", (int)taps[k], b,
			       100.0 * o.lost / TAPS, 100.0 * o.doubled / TAPS, o.late, o.worst);
			for (unsigned int e = 0; e < sizeof(every) / sizeof(*every); e++) {
				struct result r = play(every[e] * MS, taps[k] * MS, b * MS, true);

				printf("%2d ms          %4d ms %3d ms %8.2f %8.2f %8.1f %8.1f\n", (int)every[e], (int)taps[k],
				       b, 100.0 * r.lost / TAPS, 100.0 * r.doubled / TAPS, r.late, r.worst);
				/* no tap doubled while the contact bounces for less than the hold */
				CHECK(r.doubled == 0);
				/* and none lost once the contact is still for one interval */
				if (taps[k] >= every[e] + b)
					CHECK(r.lost == 0);
				CHECK(r.shortest >= 30);
			}
		}
	}
	puts(failures ? "FAILED" : "ok");
	return failures != 0;
}
