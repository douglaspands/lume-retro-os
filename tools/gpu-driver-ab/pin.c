/* pin <tid> <hex mask>: the CPUs one thread may use (the image has no taskset). */
#define _GNU_SOURCE
#include <sched.h>
#include <stdio.h>
#include <stdlib.h>

int main(int argc, char **argv) {
  if (argc != 3) return 2;
  unsigned long mask = strtoul(argv[2], NULL, 16);
  cpu_set_t set;
  CPU_ZERO(&set);
  for (int i = 0; i < 32; i++) if (mask & (1ul << i)) CPU_SET(i, &set);
  if (sched_setaffinity(atoi(argv[1]), sizeof set, &set)) { perror("sched_setaffinity"); return 1; }
  return 0;
}
