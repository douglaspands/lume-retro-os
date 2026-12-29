#!/usr/bin/env python3
"""MAC.L and MAC.W of the ARM recompiler, without and with the direct reads (patch 0021).

    .venv/bin/python tests/yabause/mac.py A B OUT

A and B: linkage_arm.s without and with the patch. Writes OUT/mac.S and OUT/mac.c; then, in the armv7 builder image (QEMU runs it):

    gcc -O2 -marm -mcpu=cortex-a7 -mfpu=neon-vfpv4 -mfloat-abi=hard -static -no-pie -o OUT/mac OUT/mac.S OUT/mac.c && OUT/mac

Both get the same registers, millions of times: numbers near the limits, the saturation on and off, both addresses equal, addresses in the
RAM, in its mirrors, at the end of a page and outside of it. MACL, MACH, both addresses, the registers a call must keep, and the order of
the calls to the memory functions must be the same."""
import sys
from pathlib import Path

C = r"""
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#define RAM 0x100000
extern uint32_t mac_locals[];
uint8_t ram[RAM + 16] __attribute__((aligned(16)));
struct regs { uint32_t r0, r1, r4, r5, r6, r7, r8, r9, r10, r12, sp; };
void mac_call(struct regs *r, void *function);
void macl_a(void), macw_a(void), macl_b(void), macw_b(void);
static uint32_t calls[8], count;
static int in_ram(uint32_t a) { return (a & 0xDE000000) == 0x06000000; }
uint32_t sh2_dynarec_read_long(uint32_t a)
{
	uint32_t v;
	if (count < 8) calls[count++] = a;
	if (!in_ram(a)) return a * 2654435761u;
	memcpy(&v, ram + (a & (RAM - 1)), 4);
	return v >> 16 | v << 16;
}
uint32_t sh2_dynarec_read_word(uint32_t a)
{
	uint16_t v;
	if (count < 8) calls[count++] = a;
	if (!in_ram(a)) return a * 2654435761u >> 16;
	memcpy(&v, ram + (a & (RAM - 1)), 2);
	return v;
}
static uint32_t seed = 1;
static uint32_t rnd(void) { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; return seed; }
static uint32_t number(void)
{
	static const uint32_t edge[] = { 0, 1, 0xFFFFFFFF, 0x7FFFFFFF, 0x80000000, 0x7FFF, 0x8000, 0xFFFF8000, 0xFFFF7FFF, 0x80000001 };
	return rnd() & 1 ? rnd() : edge[rnd() % 10] + rnd() % 3 - 1;
}
static uint32_t address(int size)
{
	static const uint32_t base[] = { 0x06000000, 0x06000000, 0x06000000, 0x26000000, 0x07F00000, 0x05C00000, 0xC0000000, 0xFFFFFE00, 0x46000000 };
	uint32_t a = rnd() % RAM;
	if (rnd() % 8 == 0) a = (a & ~0xFFF) - size;	/* the end of a page */
	return base[rnd() % 9] + (a & (RAM - 1) & ~(size - 1));
}
int main(void)
{
	void *const f[2][2] = { { macl_a, macl_b }, { macw_a, macw_b } };
	unsigned long i, direct[2] = { 0, 0 }, limited[2] = { 0, 0 };
	uint32_t *map = mac_locals + (64+88+12+88+12+4+256+256+512) / 4, n;
	for (n = 0; n < 1 << 20; n++)
		map[n] = in_ram(n << 12) ? (((uint32_t)ram - ((n << 12) & 0xFFF00000)) >> 2) | (n & 1 ? 0x40000000 : 0) : 0xFFFFFFFF;
	for (i = 0; i < 6000000; i++) {
		int word = rnd() & 1, size = word ? 2 : 4, k;
		struct regs in, out[2];
		uint32_t seen[2][8], times[2];
		uint32_t *p = (uint32_t *)&in;
		for (k = 0; k < 10; k++) p[k] = number();
		in.r4 = (rnd() & 0x3F1) | (rnd() & 1) << 1;
		in.r5 = address(size);
		in.r6 = rnd() % 4 ? address(size) : in.r5 + size;
		for (k = 0; k < 2; k++) {
			uint32_t v = number();
			if (in_ram(k ? in.r5 : in.r6)) memcpy(ram + ((k ? in.r5 : in.r6) & (RAM - 1)), &v, size);
		}
		for (k = 0; k < 2; k++) {
			out[k] = in;
			memset(calls, 0, sizeof(calls));
			count = 0;
			mac_call(&out[k], f[word][k]);
			memcpy(seen[k], calls, sizeof(calls));
			times[k] = count;
		}
		if (out[0].r0 != out[1].r0 || out[0].r1 != out[1].r1 || out[0].r4 != out[1].r4 || out[0].r5 != out[1].r5 || out[0].r6 != out[1].r6
		    || out[0].sp || out[1].sp || times[0] != 2 || (times[1] && (times[1] != 2 || memcmp(seen[0], seen[1], sizeof(calls))))) {
			printf("FAIL: %s sr %x mac %08x%08x @%08x @%08x: %08x%08x %08x%08x, calls %u %u\n", word ? "mac.w" : "mac.l", in.r4, in.r1, in.r0,
			       in.r6, in.r5, out[0].r1, out[0].r0, out[1].r1, out[1].r0, times[0], times[1]);
			return 1;
		}
		if ((times[1] == 0) != (in_ram(in.r5) && in_ram(in.r6))) {
			printf("FAIL: %08x %08x read %s\n", in.r5, in.r6, times[1] ? "with calls" : "directly");
			return 1;
		}
		direct[word] += times[1] == 0;
		if (in.r4 & 2) {
			/* the same without the saturation: another result means that it acted */
			struct regs free = in;
			free.r4 &= ~2;
			mac_call(&free, f[word][1]);
			limited[word] += times[1] == 0 && (free.r0 != out[1].r0 || free.r1 != out[1].r1);
		}
	}
	printf("PASS: %lu instructions the same; read directly: %lu mac.l, %lu mac.w; saturated after a direct read: %lu mac.l, %lu mac.w\n",
	       i, direct[0], direct[1], limited[0], limited[1]);
	return !limited[0] || !limited[1];
}
"""
CALL = """
	.arm
	.text
	.align	2
	.global	mac_call
	.type	mac_call, %function
mac_call:
	push	{r4-r11, lr}
	push	{r0}
	mov	r2, sp
	movw	r3, #:lower16:mac_saved
	movt	r3, #:upper16:mac_saved
	str	r2, [r3]
	mov	r14, r1
	movw	r11, #:lower16:mac_locals
	movt	r11, #:upper16:mac_locals
	mov	r3, r0
	ldr	r1, [r3, #4]
	ldr	r4, [r3, #8]
	ldr	r5, [r3, #12]
	ldr	r6, [r3, #16]
	ldr	r7, [r3, #20]
	ldr	r8, [r3, #24]
	ldr	r9, [r3, #28]
	ldr	r10, [r3, #32]
	ldr	r12, [r3, #36]
	ldr	r0, [r3]
	blx	r14
	movw	r3, #:lower16:mac_saved
	movt	r3, #:upper16:mac_saved
	ldr	r3, [r3]
	sub	r7, sp, r3
	movw	r2, #:lower16:mac_locals
	movt	r2, #:upper16:mac_locals
	sub	r2, r2, r11
	orr	r7, r7, r2	/* not zero: the stack or fp was not kept */
	mov	sp, r3
	pop	{r2}
	str	r0, [r2]
	str	r1, [r2, #4]
	str	r4, [r2, #8]
	str	r5, [r2, #12]
	str	r6, [r2, #16]
	str	r7, [r2, #40]
	pop	{r4-r11, pc}
	.bss
	.align	4
	.global	mac_locals
mac_locals:
	.space	1280+12+4194304
mac_saved:
	.space	4
	.text
"""


def routines(path, side):
    """macl and macw of the file, with other names."""
    text = Path(path).read_text()
    part = text[text.index("\t.global\tmacl\n"):text.index("\t.size\tmacw, .-macw\n") + len("\t.size\tmacw, .-macw\n")]
    for name in ("macl_saturation", "macw_saturation", "macl_slow", "macw_slow"):
        part = part.replace(name, name.replace("mac", f"{side}_mac"))
    for name in ("macl", "macw"):
        part = part.replace(f"\t{name}\n", f"\t{name}_{side}\n").replace(f"\t{name}, ", f"\t{name}_{side}, ")
        part = part.replace(f"\n{name}:\n", f"\n{name}_{side}:\n").replace(f".-{name}\n", f".-{name}_{side}\n")
    offsets = [line for line in text.splitlines() if "MAP_OFFSET," in line]
    return "".join(line + "\n" for line in offsets) + part


if len(sys.argv) != 4:
    sys.exit(__doc__)
out = Path(sys.argv[3])
out.mkdir(parents=True, exist_ok=True)
(out / "mac.S").write_text(CALL + routines(sys.argv[1], "a") + routines(sys.argv[2], "b") + '\t.section\t.note.GNU-stack,"",%progbits\n')
(out / "mac.c").write_text(C)
