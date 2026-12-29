/* drmwait: in which DRM call each thread of a process is stopped, and for how much of the time.
 *
 *   drmwait <pid> <interval us>        (until SIGTERM or SIGINT)
 *
 * It reads /proc/<pid>/task/<tid>/syscall at every interval. A thread that is stopped shows its
 * system call and the arguments; a thread on a CPU shows "running", so the CPU time spent inside a
 * call is not counted here. Prints:
 *   SAMPLES <n> WALL <s>
 *   WAIT <tid> <ioctl number, hex> <samples> <thread name>
 * Only calls of the DRM type ('d') are kept. The driver's own calls start at 0x40. */
#include <dirent.h>
#include <fcntl.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/syscall.h>
#include <time.h>
#include <unistd.h>

#define MAXT 128
static volatile sig_atomic_t stop;
static void end(int s) { (void)s; stop = 1; }
static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec + t.tv_nsec / 1e9; }

int main(int argc, char **argv) {
  static int tid[MAXT], fd[MAXT];
  static unsigned hits[MAXT][256];
  static char name[MAXT][32];
  int n = 0;
  if (argc != 3) return 2;
  char p[96];
  snprintf(p, sizeof p, "/proc/%d/task", atoi(argv[1]));
  DIR *d = opendir(p);
  if (!d) { puts("ERROR no process"); return 1; }
  for (struct dirent *e; (e = readdir(d)) && n < MAXT;) {
    if (atoi(e->d_name) <= 0) continue;
    tid[n] = atoi(e->d_name);
    snprintf(p, sizeof p, "/proc/%d/task/%d/comm", atoi(argv[1]), tid[n]);
    FILE *f = fopen(p, "r");
    if (f) { if (!fgets(name[n], 31, f)) name[n][0] = 0; fclose(f); name[n][strcspn(name[n], "\n")] = 0; }
    snprintf(p, sizeof p, "/proc/%d/task/%d/syscall", atoi(argv[1]), tid[n]);
    fd[n] = open(p, O_RDONLY | O_CLOEXEC);
    if (fd[n] >= 0) n++;
  }
  closedir(d);
  if (!n) { puts("ERROR no thread to read"); return 1; }
  signal(SIGTERM, end);
  signal(SIGINT, end);
  unsigned long samples = 0;
  double t0 = now();
  while (!stop) {
    for (int i = 0; i < n; i++) {
      char b[160];
      long nr;
      unsigned long a, cmd;
      ssize_t r = pread(fd[i], b, sizeof b - 1, 0);
      if (r <= 0) continue;
      b[r] = 0;
      if (sscanf(b, "%ld %lx %lx", &nr, &a, &cmd) == 3 && nr == SYS_ioctl && ((cmd >> 8) & 0xff) == 'd')
        hits[i][cmd & 0xff]++;
    }
    samples++;
    usleep(atoi(argv[2]));
  }
  printf("SAMPLES %lu WALL %.3f\n", samples, now() - t0);
  for (int i = 0; i < n; i++)
    for (int k = 0; k < 256; k++)
      if (hits[i][k]) printf("WAIT %d %02x %u %s\n", tid[i], k, hits[i][k], name[i]);
  return 0;
}
