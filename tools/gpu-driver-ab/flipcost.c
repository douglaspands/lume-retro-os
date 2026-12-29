/* flipcost: what each picture on the screen costs a program, in windows of time, for any emulator.
 *
 *   flipcost <pid> <delay s> <windows> <window s> [<calls file> <copy prefix>]
 *
 * Pictures are the page flips the kernel counted for the program (drm-page-flips in its fdinfo). For each
 * window it prints
 *   FRAMES <flips at the start> <flips at the end> WALL <s>
 *   THREAD <tid> <CPU ns> <name>
 *   WINDOW
 * With a calls file (the shared table of drmcalls.so), its content at each edge goes to <prefix>0,
 * <prefix>1, ... : N windows make N + 1 copies, taken at the same moment as the other counters. */
#include <dirent.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

enum { MAX = 256 };
struct sample { double t; long flips; int n; int tid[MAX]; unsigned long long ns[MAX]; char name[MAX][32]; };
static int pid, kms = -1;

static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec + t.tv_nsec / 1e9; }

static ssize_t slurp(const char *p, char *b, size_t n) {
  int fd = open(p, O_RDONLY | O_CLOEXEC);
  if (fd < 0) return -1;
  ssize_t r = read(fd, b, n - 1);
  close(fd);
  if (r >= 0) b[r] = 0;
  return r;
}

static long flips_of(int fd) {
  char p[64], b[4096], *q;
  snprintf(p, sizeof p, "/proc/%d/fdinfo/%d", pid, fd);
  if (slurp(p, b, sizeof b) <= 0 || !(q = strstr(b, "drm-page-flips:"))) return -1;
  return atol(q + 15);
}

static void find_kms(void) {
  char p[64];
  long most = 0;
  snprintf(p, sizeof p, "/proc/%d/fdinfo", pid);
  DIR *d = opendir(p);
  if (!d) return;
  for (struct dirent *e; (e = readdir(d));) {
    if (e->d_name[0] == '.') continue;
    long n = flips_of(atoi(e->d_name));
    if (n > most) { most = n; kms = atoi(e->d_name); }
  }
  closedir(d);
}

static int take(struct sample *s) {
  char p[96], b[1024];
  const long tick = 1000000000L / sysconf(_SC_CLK_TCK);
  snprintf(p, sizeof p, "/proc/%d/task", pid);
  DIR *d = opendir(p);
  if (!d) return 0;
  s->n = 0;
  s->t = now();
  s->flips = flips_of(kms);
  for (struct dirent *e; (e = readdir(d)) && s->n < MAX;) {
    int tid = atoi(e->d_name);
    if (tid <= 0) continue;
    /* user + system time in ticks, after the name; these kernels have no schedstat */
    unsigned long long user, sys;
    char *q;
    snprintf(p, sizeof p, "/proc/%d/task/%d/stat", pid, tid);
    if (slurp(p, b, sizeof b) <= 0 || !(q = strrchr(b, ')')) ||
        sscanf(q + 1, " %*c %*d %*d %*d %*d %*d %*u %*u %*u %*u %*u %llu %llu", &user, &sys) != 2) continue;
    s->ns[s->n] = (user + sys) * tick;
    snprintf(p, sizeof p, "/proc/%d/task/%d/comm", pid, tid);
    if (slurp(p, b, sizeof b) <= 0) strcpy(b, "?");
    b[strcspn(b, "\n")] = 0;
    snprintf(s->name[s->n], sizeof s->name[0], "%.31s", b);
    s->tid[s->n++] = tid;
  }
  closedir(d);
  return s->flips >= 0;
}

static void copy(const char *from, const char *prefix, int i) {
  static char b[65536];
  char p[256];
  ssize_t n = slurp(from, b, sizeof b);
  snprintf(p, sizeof p, "%s%d", prefix, i);
  int fd = open(p, O_WRONLY | O_CREAT | O_TRUNC, 0644);
  if (fd < 0 || n < 0 || write(fd, b, n) != n) { puts("ERROR the calls table was not copied"); exit(1); }
  close(fd);
}

int main(int argc, char **argv) {
  static struct sample s[2];
  if (argc != 5 && argc != 7) return 2;
  pid = atoi(argv[1]);
  usleep((useconds_t)(atof(argv[2]) * 1e6));
  find_kms();
  if (kms < 0) { puts("ERROR no page flips in fdinfo"); return 1; }
  if (argc == 7) copy(argv[5], argv[6], 0);
  if (!take(&s[0])) { puts("ERROR the program ended"); return 1; }
  double t0 = s[0].t;
  for (int w = 1; w <= atoi(argv[3]); w++) {
    struct sample *a = &s[(w + 1) & 1], *b = &s[w & 1];
    double left = t0 + w * atof(argv[4]) - now();
    if (left > 0) usleep((useconds_t)(left * 1e6));
    if (argc == 7) copy(argv[5], argv[6], w);
    if (!take(b)) { puts("ERROR the program ended"); return 1; }
    printf("FRAMES %ld %ld WALL %.3f\n", a->flips, b->flips, b->t - a->t);
    for (int i = 0; i < b->n; i++) {
      unsigned long long before = 0;
      for (int j = 0; j < a->n; j++) if (a->tid[j] == b->tid[i]) before = a->ns[j];
      printf("THREAD %d %llu %s\n", b->tid[i], b->ns[i] - before, b->name[i]);
    }
    puts("WINDOW");
  }
  return 0;
}
