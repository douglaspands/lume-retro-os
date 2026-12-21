/* Link cable normal mode test for two GBAs (the same ROM on both), for the
 * link harness (README.md). Build: clang for armv4t, then mkrom.py.
 *
 * The GBA with A held at boot is "A". Four phases of 240 transfers each:
 *   0: 32-bit, A drives the clock   1: 8-bit, A drives
 *   2: 32-bit, B drives             3: 8-bit, B drives
 * The slave arms (start, external clock) and waits; the master waits for SI
 * low, then starts. Each side checks the other's data. Screen (mode 3): one
 * band per phase, green = right data, red = wrong, blue = timeouts; a white
 * line under a band when the phase ended. Everything is inlined into _start,
 * with no data sections, so the code runs from ROM as it is. */
#define R16(a) (*(volatile unsigned short *)(a))
#define R32(a) (*(volatile unsigned int *)(a))
#define DISPCNT 0x04000000
#define VCOUNT 0x04000006
#define SIODATA32 0x04000120
#define SIOCNT 0x04000128
#define SIODATA8 0x0400012A
#define KEYINPUT 0x04000130
#define RCNT 0x04000134
#define VRAM 0x06000000
#define N 240

static inline __attribute__((always_inline)) int wait_clear(unsigned addr, unsigned mask, int frames) {
  unsigned last = R16(VCOUNT);
  int f = 0;
  while (R16(addr) & mask) {
    unsigned v = R16(VCOUNT);
    if (v < last && ++f > frames)
      return 0;
    last = v;
  }
  return 1;
}

static inline __attribute__((always_inline)) void wait_frames(int frames) {
  unsigned last = R16(VCOUNT);
  int f = 0;
  while (f < frames) {
    unsigned v = R16(VCOUNT);
    if (v < last)
      f++;
    last = v;
  }
}

static inline __attribute__((always_inline)) void px(int x, int y, unsigned short c) {
  R16(VRAM + (y * 240 + x) * 2) = c;
}

void _start(void) {
  int phase, i, a;
  R16(DISPCNT) = 0x0403;
  R16(RCNT) = 0;
  R16(SIOCNT) = 0x0008;   /* normal mode, SO high (not ready) */
  wait_frames(90);
  a = !(R16(KEYINPUT) & 1);
  /* A marker: a white box top left on the A side */
  if (a)
    for (i = 0; i < 6; i++) { px(i, 0, 0x7FFF); px(i, 1, 0x7FFF); }
  wait_frames(60);
  for (phase = 0; phase < 4; phase++) {
    int bits32 = !(phase & 1);
    int master = (phase < 2) ? a : !a;
    unsigned w = bits32 ? 0x1000 : 0;
    int to = 0, y0 = 4 + phase * 36;
    for (i = 0; i < N; i++) {
      unsigned mine, want, got;
      if (bits32) {
        mine = (master ? 0xA5000000u : 0x5A000000u) | ((unsigned)phase << 16) | i;
        want = (master ? 0x5A000000u : 0xA5000000u) | ((unsigned)phase << 16) | i;
      } else {
        mine = (master ? 0 : 0x80) | (i & 0x7F);
        want = (master ? 0x80 : 0) | (i & 0x7F);
      }
      if (master) {
        /* SO high: a master is no ready slave for the other side */
        R16(SIOCNT) = w | 0x9;
        if (bits32) R32(SIODATA32) = mine; else R16(SIODATA8) = mine;
        if (!wait_clear(SIOCNT, 0x4, 120)) { to++; continue; }   /* slave ready */
        R16(SIOCNT) = w | 0x9 | 0x80;
        if (!wait_clear(SIOCNT, 0x80, 120)) { to++; R16(SIOCNT) = w | 0x9; continue; }
      } else {
        R16(SIOCNT) = w | 0x8;
        if (bits32) R32(SIODATA32) = mine; else R16(SIODATA8) = mine;
        R16(SIOCNT) = w | 0x80;          /* armed, SO low: ready */
        if (!wait_clear(SIOCNT, 0x80, 240)) { to++; R16(SIOCNT) = w | 0x8; continue; }
        R16(SIOCNT) = w | 0x8;           /* SO high: busy */
      }
      got = bits32 ? R32(SIODATA32) : (R16(SIODATA8) & 0xFF);
      {
        unsigned short c = got == want ? 0x03E0 : 0x001F;
        int y;
        for (y = 0; y < 24; y++)
          px(i, y0 + y, c);
      }
    }
    for (i = 0; i < to && i < N; i++)
      px(i, y0 + 25, 0x7C00);
    for (i = 0; i < N; i++)
      px(i, y0 + 28, 0x7FFF);
    wait_frames(30);
  }
  for (;;)
    ;
}
