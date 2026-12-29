/* menuflip: how long RetroArch keeps the screen still when its menu opens or closes.
 *
 *   menuflip <pid> <seconds>
 *
 * It asks for MENU_TOGGLE on UDP 55355 and reads, about every millisecond, the page flips the process
 * did (drm-page-flips in the fdinfo of the display). Prints, in ms after the request:
 *   FLIPS <n>
 *   FIRST <time of each of the first 8 flips>
 *   GAP <longest time without a flip> <when it began>
 * The first picture of the menu is the flip that ends the longest gap, when loading it is what takes
 * the time; with no gap above two refreshes, the menu came with the next pictures. */
#include <arpa/inet.h>
#include <dirent.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <time.h>
#include <unistd.h>

static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec * 1e3 + t.tv_nsec / 1e6; }

static long flips(int fd) {
  char b[4096];
  ssize_t n = pread(fd, b, sizeof b - 1, 0);
  if (n <= 0) return -1;
  b[n] = 0;
  char *p = strstr(b, "drm-page-flips:");
  return p ? atol(p + 15) : -1;
}

int main(int argc, char **argv) {
  if (argc != 3) return 2;
  char p[128];
  int fd = -1;
  long most = 0;
  snprintf(p, sizeof p, "/proc/%d/fdinfo", atoi(argv[1]));
  DIR *d = opendir(p);
  if (!d) { puts("ERROR no process"); return 1; }
  for (struct dirent *e; (e = readdir(d));) {
    if (atoi(e->d_name) <= 0) continue;
    snprintf(p, sizeof p, "/proc/%d/fdinfo/%d", atoi(argv[1]), atoi(e->d_name));
    int f = open(p, O_RDONLY | O_CLOEXEC);
    if (f < 0) continue;
    long n = flips(f);
    if (n > most) { if (fd >= 0) close(fd); fd = f; most = n; } else close(f);
  }
  closedir(d);
  if (fd < 0) { puts("ERROR no page flips in fdinfo"); return 1; }
  struct sockaddr_in a = { .sin_family = AF_INET, .sin_port = htons(55355) };
  a.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
  int s = socket(AF_INET, SOCK_DGRAM, 0);
  long n = flips(fd), count = 0;
  double t0 = now(), last = t0, gap = 0, began = 0, first[8];
  sendto(s, "MENU_TOGGLE", 11, 0, (void *)&a, sizeof a);
  while (now() - t0 < atof(argv[2]) * 1e3) {
    long m = flips(fd);
    double t = now();
    if (m > n) {
      if (count < 8) first[count] = t - t0;
      if (t - last > gap) { gap = t - last; began = last - t0; }
      count += m - n;
      n = m;
      last = t;
    }
    usleep(1000);
  }
  if (now() - last > gap) { gap = now() - last; began = last - t0; }
  printf("FLIPS %ld\nFIRST", count);
  for (int i = 0; i < 8 && i < count; i++) printf(" %.0f", first[i]);
  printf("\nGAP %.0f %.0f\n", gap, began);
  return 0;
}
