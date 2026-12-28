/* framecost: the CPU cost of a fixed range of frames of a running RetroArch, and (with -p) where
 * the program counter was, on the console itself.
 *
 * (-e -1: with -p, every page fault and not the time)
 *   framecost <pid> <first frame> <last frame> <timeout s> [-l <frame>] [-p <hz>] [-e <raw event>] [-c]
 *
 * RetroArch says its frame number on UDP 55355 (GET_STATUS ... ,frames=<n>). From the first poll at
 * or after <first> to the first one at or after <last>:
 *   LOADED <n>                      (-l: LOAD_STATE of the current slot was asked at frame <n>)
 *   FRAMES <n1> <n2> WALL <s>
 *   THREAD <tid> <cpu ns> <name>
 *   COUNT <name> <value>            (-c: hardware counters of the main thread)
 *   PC <tid> <u|k> <hex ip> <samples>  (-p)
 *   KERNEL <function> <samples>     (-p; the first thread's, from /proc/kallsyms)
 *   MAP <line of /proc/pid/maps>    (-p; only mappings with x, file names cut to the last part)
 * Nothing about the game is printed: the content name in the reply is never kept. */
#define _GNU_SOURCE
#include <arpa/inet.h>
#include <dirent.h>
#include <linux/perf_event.h>
#include <poll.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <sys/socket.h>
#include <sys/syscall.h>
#include <time.h>
#include <unistd.h>

#define MAXT 64
#define MAXK 262144
#define PAGES 64
static int tids[MAXT], ntid, fds[MAXT];
static void *rings[MAXT];
static uint64_t cpu0[MAXT];
static char names[MAXT][32];

static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec + t.tv_nsec / 1e9; }

static int sock;
static long frames(void) {
  char b[2048]; long f = -1;
  struct sockaddr_in a = { .sin_family = AF_INET, .sin_port = htons(55355) };
  a.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
  while (recv(sock, b, sizeof b, MSG_DONTWAIT) > 0) {}
  sendto(sock, "GET_STATUS", 10, 0, (void *)&a, sizeof a);
  struct pollfd p = { sock, POLLIN, 0 };
  if (poll(&p, 1, 400) != 1) return -1;
  ssize_t n = recv(sock, b, sizeof b - 1, 0);
  if (n <= 0) return -1;
  b[n] = 0;
  for (char *q = b; (q = strstr(q, ",frames=")); q += 8) f = atol(q + 8);
  return f;
}

static void load_state(void) {
  struct sockaddr_in a = { .sin_family = AF_INET, .sin_port = htons(55355) };
  a.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
  sendto(sock, "LOAD_STATE", 10, 0, (void *)&a, sizeof a);
}

static int clk[MAXT];
static int popen_ev(uint32_t type, uint64_t config, int tid, int hz) {
  struct perf_event_attr a; memset(&a, 0, sizeof a);
  a.size = sizeof a; a.type = type; a.config = config;
  /* page faults are few: every one of them, not a rate */
  if (hz && type == PERF_TYPE_SOFTWARE && config == PERF_COUNT_SW_PAGE_FAULTS) { a.sample_period = 1; a.sample_type = PERF_SAMPLE_IP; }
  else if (hz) { a.freq = 1; a.sample_freq = hz; a.sample_type = PERF_SAMPLE_IP; a.disabled = 0; }
  else a.read_format = PERF_FORMAT_TOTAL_TIME_ENABLED | PERF_FORMAT_TOTAL_TIME_RUNNING;
  return syscall(SYS_perf_event_open, &a, tid, -1, -1, 0);
}

static uint64_t cpu_ns(int pid, int tid) {
  (void)pid;
  uint64_t v[3] = { 0 };
  for (int i = 0; i < ntid; i++)
    if (tids[i] == tid) {
      if (!clk[i]) clk[i] = popen_ev(PERF_TYPE_SOFTWARE, PERF_COUNT_SW_TASK_CLOCK, tid, 0);
      if (read(clk[i], v, sizeof v) != (ssize_t)sizeof v) return 0;
    }
  return v[0];
}

/* histogram: open hash of (thread index, kernel?, ip) */
#define HN (1 << 18)
static struct { uint64_t ip; uint32_t n; uint8_t t, k; } *hist;
static void add(int t, int k, uint64_t ip) {
  uint32_t h = (uint32_t)((ip * 0x9E3779B97F4A7C15ULL) >> 40) ^ (t * 7919 + k);
  for (h &= HN - 1;; h = (h + 1) & (HN - 1)) {
    if (!hist[h].n) { hist[h].ip = ip; hist[h].t = t; hist[h].k = k; hist[h].n = 1; return; }
    if (hist[h].ip == ip && hist[h].t == t && hist[h].k == k) { hist[h].n++; return; }
  }
}
static unsigned long lost;
static void drain(void) {
  long pg = sysconf(_SC_PAGESIZE);
  for (int i = 0; i < ntid; i++) {
    if (!rings[i]) continue;
    struct perf_event_mmap_page *m = rings[i];
    uint8_t *d = (uint8_t *)rings[i] + pg; uint64_t sz = PAGES * pg, head = m->data_head, tail = m->data_tail;
    __sync_synchronize();
    while (tail < head) {
      struct perf_event_header h; uint64_t ip;
      for (size_t j = 0; j < sizeof h; j++) ((uint8_t *)&h)[j] = d[(tail + j) % sz];
      if (!h.size) break;
      if (h.type == PERF_RECORD_SAMPLE) {
        for (size_t j = 0; j < 8; j++) ((uint8_t *)&ip)[j] = d[(tail + sizeof h + j) % sz];
        add(i, (h.misc & PERF_RECORD_MISC_CPUMODE_MASK) == PERF_RECORD_MISC_KERNEL, ip);
      } else if (h.type == PERF_RECORD_LOST) lost++;
      tail += h.size;
    }
    __sync_synchronize();
    m->data_tail = tail;
  }
}

static struct { uint64_t a; uint32_t n; char s[52]; } *ks;
static int nks;
static int byaddr(const void *a, const void *b) { uint64_t x = *(const uint64_t *)a, y = *(const uint64_t *)b; return x < y ? -1 : x > y; }
static void kernel(void) {
  FILE *f = fopen("/proc/kallsyms", "r"); char l[512], t;
  ks = calloc(MAXK, sizeof *ks);
  while (f && ks && nks < MAXK && fgets(l, sizeof l, f)) {
    unsigned long long a; char n[256];
    if (sscanf(l, "%llx %c %255s", &a, &t, n) == 3 && (t == 't' || t == 'T')) { ks[nks].a = a; snprintf(ks[nks].s, sizeof ks[nks].s, "%s", n); nks++; }
  }
  if (f) fclose(f);
  qsort(ks, nks, sizeof *ks, byaddr);
  for (int i = 0; i < HN; i++) if (hist[i].n && hist[i].k) {
    int lo = 0, hi = nks;
    while (lo < hi) { int m = (lo + hi) / 2; if (ks[m].a <= hist[i].ip) lo = m + 1; else hi = m; }
    if (lo && !hist[i].t) ks[lo - 1].n += hist[i].n;
  }
  for (int i = 0; i < nks; i++) if (ks[i].n) printf("KERNEL %s %u\n", ks[i].s, ks[i].n);
}

static const struct { const char *name; uint32_t type; uint64_t config; } ev[] = {
  { "cycles", PERF_TYPE_HARDWARE, PERF_COUNT_HW_CPU_CYCLES },
  { "instructions", PERF_TYPE_HARDWARE, PERF_COUNT_HW_INSTRUCTIONS },
  { "l1i_refill", PERF_TYPE_RAW, 0x01 }, { "l1d_refill", PERF_TYPE_RAW, 0x03 },
  { "l2d_refill", PERF_TYPE_RAW, 0x17 }, { "br_mispred", PERF_TYPE_RAW, 0x10 },
};
#define NEV (int)(sizeof ev / sizeof *ev)

int main(int argc, char **argv) {
  if (argc < 5) return 2;
  int pid = atoi(argv[1]), hz = 0, count = 0, raw = 0; long f1 = atol(argv[2]), f2 = atol(argv[3]), load = -1;
  double limit = now() + atof(argv[4]);
  for (int i = 5; i < argc; i++) {
    if (!strcmp(argv[i], "-l") && i + 1 < argc) load = atol(argv[++i]);
    else if (!strcmp(argv[i], "-p") && i + 1 < argc) hz = atoi(argv[++i]);
    else if (!strcmp(argv[i], "-e") && i + 1 < argc) raw = strtol(argv[++i], NULL, 0);
    else if (!strcmp(argv[i], "-c")) count = 1;
  }
  sock = socket(AF_INET, SOCK_DGRAM, 0);
  hist = calloc(HN, sizeof *hist);
  long n1;
  if (load >= 0) {
    while ((n1 = frames()) < load) { if (now() > limit) { puts("ERROR timeout before the load"); return 1; } usleep(4000); }
    load_state(); printf("LOADED %ld\n", n1);
  }
  while ((n1 = frames()) < f1) { if (now() > limit) { puts("ERROR timeout before the first frame"); return 1; } usleep(4000); }
  char p[96];
  snprintf(p, sizeof p, "/proc/%d/task", pid);
  DIR *dir = opendir(p); struct dirent *e;
  if (!dir) { puts("ERROR no process"); return 1; }
  while ((e = readdir(dir)) && ntid < MAXT) if (atoi(e->d_name) > 0) tids[ntid++] = atoi(e->d_name);
  closedir(dir);
  for (int i = 0; i < ntid; i++) {
    char c[96]; snprintf(c, sizeof c, "/proc/%d/task/%d/comm", pid, tids[i]);
    FILE *f = fopen(c, "r"); if (f) { if (!fgets(names[i], 31, f)) names[i][0] = 0; fclose(f); names[i][strcspn(names[i], "\n")] = 0; }
    cpu0[i] = cpu_ns(pid, tids[i]);
  }
  double t1 = now();
  int cfd[NEV];
  for (int i = 0; i < NEV; i++) { cfd[i] = count ? popen_ev(ev[i].type, ev[i].config, pid, 0) : -1; }
  if (hz) for (int i = 0; i < ntid; i++) {
    fds[i] = raw == -1 ? popen_ev(PERF_TYPE_SOFTWARE, PERF_COUNT_SW_PAGE_FAULTS, tids[i], hz)
           : raw ? popen_ev(PERF_TYPE_RAW, raw, tids[i], hz) : popen_ev(PERF_TYPE_SOFTWARE, PERF_COUNT_SW_CPU_CLOCK, tids[i], hz);
    if (fds[i] < 0) { perror("perf_event_open"); continue; }
    rings[i] = mmap(0, (1 + PAGES) * sysconf(_SC_PAGESIZE), PROT_READ | PROT_WRITE, MAP_SHARED, fds[i], 0);
    if (rings[i] == MAP_FAILED) { perror("mmap"); rings[i] = NULL; }
  }
  long n2; double last = 0;
  for (;;) {
    if (hz) drain();
    n2 = -1;
    double t = now();
    if (t - last > 0.03) { n2 = frames(); last = t; }
    if (n2 >= f2) break;
    if (now() > limit) { puts("ERROR timeout"); return 1; }
    usleep(5000);
  }
  double t2 = now();
  for (int i = 0; i < ntid; i++) printf("THREAD %d %llu %s\n", tids[i], (unsigned long long)(cpu_ns(pid, tids[i]) - cpu0[i]), names[i]);
  printf("FRAMES %ld %ld WALL %.3f\n", n1, n2, t2 - t1);
  for (int i = 0; i < NEV; i++) if (cfd[i] >= 0) {
    uint64_t v[3]; if (read(cfd[i], v, sizeof v) == (ssize_t)sizeof v && v[2])
      printf("COUNT %s %.0f\n", ev[i].name, v[2] ? (double)v[0] * v[1] / v[2] : -1.0);
  }
  if (hz) {
    drain();
    kernel();
    for (int i = 0; i < HN; i++) if (hist[i].n)
      printf("PC %d %c %llx %u\n", tids[hist[i].t], hist[i].k ? 'k' : 'u', (unsigned long long)hist[i].ip, hist[i].n);
    printf("LOST %lu\n", lost);
    char l[1024]; snprintf(p, sizeof p, "/proc/%d/maps", pid);
    FILE *f = fopen(p, "r");
    while (f && fgets(l, sizeof l, f)) {
      char range[64], perm[8], off[24], dev[16], ino[24], path[512] = "";
      if (sscanf(l, "%63s %7s %23s %15s %23s %511[^\n]", range, perm, off, dev, ino, path) < 5 || perm[2] != 'x') continue;
      char *s = strrchr(path, '/');
      printf("MAP %s %s %s\n", range, off, s ? s + 1 : *path ? path : "anon");
    }
  }
  return 0;
}
