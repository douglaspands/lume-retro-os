/* pauseat: stop RetroArch at one frame, so a picture of two runs can be compared point by point.
 *
 *   pauseat <frame> <timeout s>     pauses a little before it and steps to it; prints "AT <frame>"
 *   pauseat go                      goes on
 *
 * Over the network commands (UDP 55355): GET_STATUS, PAUSE_TOGGLE, FRAMEADVANCE. The name of the game in the
 * answer is never printed. */
#include <arpa/inet.h>
#include <poll.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <time.h>
#include <unistd.h>

static int s;
static void say(const char *what) { send(s, what, strlen(what), 0); }
static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec + t.tv_nsec / 1e9; }

/* the frame, or -1; paused says which state it is in */
static long state(int *paused) {
  char b[2048]; struct pollfd p = { s, POLLIN, 0 };
  while (poll(&p, 1, 0) > 0) recv(s, b, sizeof b, 0);          /* an answer that came late */
  say("GET_STATUS");
  if (poll(&p, 1, 500) <= 0) return -1;
  ssize_t n = recv(s, b, sizeof b - 1, 0);
  if (n <= 0) return -1;
  b[n] = 0; *paused = strstr(b, "PAUSED") != NULL;
  char *f = strstr(b, "frames=");
  return f ? atol(f + 7) : -1;
}

int main(int argc, char **argv) {
  struct sockaddr_in to = { .sin_family = AF_INET, .sin_port = htons(55355), .sin_addr.s_addr = htonl(INADDR_LOOPBACK) };
  int paused = 0;
  s = socket(AF_INET, SOCK_DGRAM, 0);
  if (argc < 2 || connect(s, (void *)&to, sizeof to)) return 2;
  if (!strcmp(argv[1], "go")) { if (state(&paused) >= 0 && paused) say("PAUSE_TOGGLE"); return 0; }
  long want = atol(argv[1]), at = -1;
  double end = now() + (argc > 2 ? atof(argv[2]) : 60);
  while (now() < end && (at = state(&paused)) < want - 12) usleep(20000);
  if (at >= 0 && !paused) say("PAUSE_TOGGLE");
  for (int i = 0; i < 50 && !paused; i++) { usleep(20000); at = state(&paused); }
  while (paused && at < want && now() < end) {
    long before = at;
    say("FRAMEADVANCE");
    for (int i = 0; i < 25 && at <= before; i++) { usleep(20000); at = state(&paused); }
  }
  printf("%s %ld\n", paused && at == want ? "AT" : "MISSED", at);
  return !(paused && at == want);
}
