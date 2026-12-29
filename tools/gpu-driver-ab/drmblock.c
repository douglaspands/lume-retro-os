/* drmblock: a program that is stopped in a DRM call most of the time, to prove that drmwait sees it.
 *
 *   drmblock <card> <seconds>
 *
 * It waits for the next refresh of the screen again and again (DRM_IOCTL_WAIT_VBLANK, number 3a).
 * drmwait on this process has to show 3a in nearly every sample. */
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <time.h>

struct vblank { unsigned type, sequence; unsigned long a, b; };   /* the request and the reply */

int main(int argc, char **argv) {
  if (argc != 3) return 2;
  int fd = open(argv[1], O_RDWR | O_CLOEXEC), n = 0;
  if (fd < 0) { perror("open"); return 1; }
  time_t end = time(NULL) + atoi(argv[2]);
  while (time(NULL) < end) {
    struct vblank v;
    memset(&v, 0, sizeof v);
    v.type = 1;        /* relative */
    v.sequence = 1;
    if (ioctl(fd, _IOWR('d', 0x3a, struct vblank), &v)) { perror("wait"); return 1; }
    n++;
  }
  printf("REFRESHES %d\n", n);
  return 0;
}
