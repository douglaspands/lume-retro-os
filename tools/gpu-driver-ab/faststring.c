/* memcpy, memset and memcmp for the Cortex-A7, to try over musl's with LD_PRELOAD.
 *
 * musl compares byte by byte and fills with integer registers; both weigh in the profile of an
 * emulator. Unaligned word and NEON accesses are fine on normal memory (ARMv7, SCTLR.A = 0), which
 * is what every buffer of a program is, the driver's write-combined ones included.
 *
 * gcc -O2 -mcpu=cortex-a7 -mfpu=neon-vfpv4 -mfloat-abi=hard -fno-builtin \
 *     -fno-tree-loop-distribute-patterns -shared -fPIC -nostdlib */
#include <arm_neon.h>
#include <stddef.h>
#include <stdint.h>

struct u32 { uint32_t v; } __attribute__((packed, may_alias));
struct u16 { uint16_t v; } __attribute__((packed, may_alias));
#define W(p) (((struct u32 *)(p))->v)
#define H(p) (((struct u16 *)(p))->v)
#define CW(p) (((const struct u32 *)(p))->v)
#define CH(p) (((const struct u16 *)(p))->v)

void *memcpy(void *restrict dest, const void *restrict src, size_t n)
{
  uint8_t *d = dest;
  const uint8_t *s = src;

  if (n < 16) {
    if (n >= 8) {
      uint32_t a = CW(s), b = CW(s + 4), y = CW(s + n - 8), z = CW(s + n - 4);
      W(d) = a; W(d + 4) = b; W(d + n - 8) = y; W(d + n - 4) = z;
    } else if (n >= 4) {
      uint32_t a = CW(s), z = CW(s + n - 4);
      W(d) = a; W(d + n - 4) = z;
    } else if (n >= 2) {
      uint16_t a = CH(s), z = CH(s + n - 2);
      H(d) = a; H(d + n - 2) = z;
    } else if (n) {
      *d = *s;
    }
    return dest;
  }

  const uint8_t *send = s + n;
  uint8_t *dend = d + n;
  uint8x16_t last = vld1q_u8(send - 16);

  if (n >= 64) {
    size_t skip = -(uintptr_t)d & 15;
    if (skip) {
      vst1q_u8(d, vld1q_u8(s));
      d += skip; s += skip; n -= skip;
    }
    while (n >= 64) {
      __builtin_prefetch(s + 192);
      uint8x16x2_t a = { { vld1q_u8(s), vld1q_u8(s + 16) } };
      uint8x16x2_t b = { { vld1q_u8(s + 32), vld1q_u8(s + 48) } };
      uint8_t *q = __builtin_assume_aligned(d, 16);
      vst1q_u8(q, a.val[0]); vst1q_u8(q + 16, a.val[1]);
      vst1q_u8(q + 32, b.val[0]); vst1q_u8(q + 48, b.val[1]);
      d += 64; s += 64; n -= 64;
    }
  }
  while (n >= 16) {
    vst1q_u8(d, vld1q_u8(s));
    d += 16; s += 16; n -= 16;
  }
  if (n)
    vst1q_u8(dend - 16, last);
  return dest;
}

void *memset(void *dest, int c, size_t n)
{
  uint8_t *d = dest;
  uint32_t w = (uint8_t)c * 0x01010101u;

  if (n < 16) {
    if (n >= 8) {
      W(d) = w; W(d + 4) = w; W(d + n - 8) = w; W(d + n - 4) = w;
    } else if (n >= 4) {
      W(d) = w; W(d + n - 4) = w;
    } else if (n >= 2) {
      H(d) = w; H(d + n - 2) = w;
    } else if (n) {
      *d = w;
    }
    return dest;
  }

  uint8_t *end = d + n;
  uint8x16_t v = vreinterpretq_u8_u32(vdupq_n_u32(w));
  vst1q_u8(d, v);
  size_t skip = 16 - ((uintptr_t)d & 15);
  d += skip;
  while (end - d >= 64) {
    uint8_t *q = __builtin_assume_aligned(d, 16);
    vst1q_u8(q, v); vst1q_u8(q + 16, v); vst1q_u8(q + 32, v); vst1q_u8(q + 48, v);
    d += 64;
  }
  while (end - d >= 16) {
    vst1q_u8(d, v);
    d += 16;
  }
  vst1q_u8(end - 16, v);
  return dest;
}

int memcmp(const void *left, const void *right, size_t n)
{
  const uint8_t *a = left, *b = right;

  while (n >= 16) {
    uint32_t x = CW(a) ^ CW(b), y = CW(a + 4) ^ CW(b + 4);
    uint32_t z = CW(a + 8) ^ CW(b + 8), t = CW(a + 12) ^ CW(b + 12);
    if (x | y | z | t)
      break;
    a += 16; b += 16; n -= 16;
  }
  while (n >= 4) {
    uint32_t x = CW(a), y = CW(b);
    if (x != y) {
      x = __builtin_bswap32(x); y = __builtin_bswap32(y);
      return x < y ? -1 : 1;
    }
    a += 4; b += 4; n -= 4;
  }
  for (; n; n--, a++, b++)
    if (*a != *b)
      return *a - *b;
  return 0;
}
