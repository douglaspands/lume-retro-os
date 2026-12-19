/*
 * cpu_clock_stress: does the CPU still compute right while its clock changes?
 *
 * One worker per core repeats a computation with a known result while the main thread changes
 * the clock through the `userspace` governor. A wrong result, SIGSEGV, SIGILL or SIGBUS means
 * the CPU ran something else (psp-n64-portmaster 10.5: the PS1 crash of the GA36).
 *
 *   cpu_clock_stress <seconds> <dwell_us> <kHz>[,<kHz>...]
 *
 * One frequency only = the control run with a still clock. The caller saves and restores the
 * governor. Prints the number of changes and of failures; exit 0 without failures, 1 with.
 */
#define _GNU_SOURCE
#include <fcntl.h>
#include <pthread.h>
#include <sched.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

#define CPUFREQ "/sys/devices/system/cpu/cpu0/cpufreq/"
#define WORDS 8192 /* 32 KiB: the L1 of the Cortex-A7, refilled from the L2 */
#define MAX_CPUS 8

static volatile int stop;
static volatile unsigned long changes;
static unsigned long loops[MAX_CPUS], wrong[MAX_CPUS];

static double now(void)
{
	struct timespec t;

	clock_gettime(CLOCK_MONOTONIC, &t);
	return t.tv_sec + t.tv_nsec / 1e9;
}

/* integer, multiply, branch and memory work, then a float pass the compiler can vectorise */
static uint32_t work(uint32_t *buf, float *fbuf, uint32_t seed)
{
	uint32_t x = seed, h = 2166136261u;
	float f = 0;
	int i;

	for (i = 0; i < WORDS; i++) {
		x ^= x << 13;
		x ^= x >> 17;
		x ^= x << 5;
		buf[i] = x;
	}
	for (i = 0; i < WORDS; i++) {
		uint32_t v = buf[(buf[i] ^ i) & (WORDS - 1)];

		h = (v & 1) ? (h ^ v) * 16777619u : (h + v) * 2654435761u;
	}
	for (i = 0; i < 1024; i++)
		fbuf[i] = (float)(buf[i] & 0xff) * 0.5f;
	for (i = 0; i < 1024; i++)
		f += fbuf[i];
	return h ^ (uint32_t)f;
}

static void *worker(void *arg)
{
	long cpu = (long)arg;
	uint32_t *buf = malloc(WORDS * sizeof(*buf));
	float *fbuf = malloc(1024 * sizeof(*fbuf));
	uint32_t seed = 0x9e3779b9u + cpu, want;
	cpu_set_t set;

	CPU_ZERO(&set);
	CPU_SET(cpu, &set);
	pthread_setaffinity_np(pthread_self(), sizeof(set), &set);
	want = work(buf, fbuf, seed); /* before the first change: the main thread waits */
	while (!stop) {
		if (work(buf, fbuf, seed) != want)
			wrong[cpu]++;
		loops[cpu]++;
	}
	return NULL;
}

static void fault(int sig, siginfo_t *si, void *ctx)
{
	char line[160];
	int n = snprintf(line, sizeof(line), "FAULT signal=%d addr=%p after %lu changes\n", sig,
			 si->si_addr, changes);

	(void)ctx;
	if (write(1, line, n) < 0)
		_exit(2);
	_exit(1);
}

int main(int argc, char **argv)
{
	struct sigaction sa = { .sa_sigaction = fault, .sa_flags = SA_SIGINFO };
	pthread_t th[MAX_CPUS];
	char *freq[32], *p;
	int nfreq = 0, cpus = sysconf(_SC_NPROCESSORS_ONLN), fd, i;
	unsigned long bad = 0, total = 0;
	unsigned int rnd = 1, dwell;
	double end, start;

	if (argc != 4) {
		fprintf(stderr, "usage: cpu_clock_stress <seconds> <dwell_us> <kHz>[,<kHz>...]\n");
		return 2;
	}
	dwell = atoi(argv[2]);
	for (p = strtok(argv[3], ","); p && nfreq < 32; p = strtok(NULL, ","))
		freq[nfreq++] = p;
	if (cpus > MAX_CPUS)
		cpus = MAX_CPUS;
	fd = open(CPUFREQ "scaling_setspeed", O_WRONLY);
	if (fd < 0 || nfreq == 0 || pwrite(fd, freq[0], strlen(freq[0]), 0) < 0) {
		perror("scaling_setspeed (userspace governor?)");
		return 2;
	}
	sigaction(SIGSEGV, &sa, NULL);
	sigaction(SIGILL, &sa, NULL);
	sigaction(SIGBUS, &sa, NULL);
	for (i = 0; i < cpus; i++)
		pthread_create(&th[i], NULL, worker, (void *)(long)i);
	usleep(200000);
	start = now();
	end = start + atof(argv[1]);
	for (i = 0; now() < end;) {
		if (nfreq > 1) {
			/* a random other frequency: every pair, up and down */
			i = (i + 1 + rand_r(&rnd) % (nfreq - 1)) % nfreq;
			if (pwrite(fd, freq[i], strlen(freq[i]), 0) < 0) {
				/* EINVAL: another program took the governor */
				fprintf(stderr, "after %lu changes: ", changes);
				perror("scaling_setspeed");
				return 2;
			}
			changes++;
		}
		usleep(dwell);
	}
	stop = 1;
	for (i = 0; i < cpus; i++) {
		pthread_join(th[i], NULL);
		bad += wrong[i];
		total += loops[i];
	}
	printf("%.0f s, %lu changes, %lu loops, %lu wrong results\n", now() - start, changes, total, bad);
	return bad ? 1 : 0;
}
