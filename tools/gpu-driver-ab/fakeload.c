/* fakeload: one more busy thread inside a program, to see what a second thread would cost it.
 *
 *   FAKELOAD=<us of CPU per turn>:<MB copied per turn>[:<turns per second>] LD_PRELOAD=fakeload.so <program>
 *
 * Each turn (60 per second) the thread copies that many MB between two blocks larger than the caches, and
 * then computes in its registers until it has used that much CPU time. With 0 MB it only computes. The
 * thread is born in the program, so it has the program's priority, CPUs and group, and is seen by
 * whatever watches the program. It is called "fakeload". It takes no lock and touches nothing of the
 * program. A turn that ends late is not made up for: the next one starts from there.
 * It does not show the waits between two threads that really share work. */
#define _GNU_SOURCE
#include <pthread.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

enum { BLOCK_MB = 8 };
static long want_us, copy_mb, per_second = 60;

static uint64_t ns(clockid_t c) { struct timespec t; clock_gettime(c, &t); return t.tv_sec * 1000000000ull + t.tv_nsec; }

static void *work(void *none) {
  const size_t mb = 1 << 20;
  char *from = NULL, *to = NULL;
  volatile uint64_t keep;
  uint64_t x = 88172645463325252ull, next = ns(CLOCK_MONOTONIC);
  size_t at = 0;

  if (copy_mb) {
    from = malloc(BLOCK_MB * mb);
    to = malloc(BLOCK_MB * mb);
    if (!from || !to) return none;
    memset(from, 1, BLOCK_MB * mb);
    memset(to, 2, BLOCK_MB * mb);
  }
  for (;;) {
    uint64_t start = ns(CLOCK_THREAD_CPUTIME_ID), now;
    for (long i = 0; i < copy_mb; i++) {
      memcpy(to + at * mb, from + at * mb, mb);
      __asm__ volatile("" : : "r"(to) : "memory");
      at = (at + 1) % BLOCK_MB;
    }
    while (ns(CLOCK_THREAD_CPUTIME_ID) - start < (uint64_t)want_us * 1000) {
      for (int i = 0; i < 2000; i++) { x ^= x << 13; x ^= x >> 7; x ^= x << 17; }
      keep = x;
    }
    next += 1000000000ull / per_second;
    now = ns(CLOCK_MONOTONIC);
    if (now > next) next = now;
    struct timespec t = {next / 1000000000ull, next % 1000000000ull};
    clock_nanosleep(CLOCK_MONOTONIC, TIMER_ABSTIME, &t, NULL);
  }
  (void)keep;
  return none;
}

__attribute__((constructor)) static void begin(void) {
  const char *ask = getenv("FAKELOAD");
  pthread_t thread;
  sigset_t all, old;

  if (!ask || sscanf(ask, "%ld:%ld:%ld", &want_us, &copy_mb, &per_second) < 2 || want_us < 0 || copy_mb < 0 || per_second < 1) return;
  /* the signals of the program stay with its own threads */
  sigfillset(&all);
  pthread_sigmask(SIG_SETMASK, &all, &old);
  if (!pthread_create(&thread, NULL, work, NULL)) {
    pthread_setname_np(thread, "fakeload");
    pthread_detach(thread);
  }
  pthread_sigmask(SIG_SETMASK, &old, NULL);
}
