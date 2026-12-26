/* neogeo-pocket-core 5.1: does the core emulate exactly the same on every architecture?
 *
 * A derivative of tools/core-ab-harness/staterun.c for this question: it generates its own BIOS and
 * cartridge files (no proprietary file), drives both controllers, the sticks and the keyboard by a
 * fixed script, and writes one line per frame with a hash of the picture, of the sound and of the
 * save state. Two builds are equal when their traces are equal; a state carries over when a run
 * that loads it, in a process that was playing something else, gives the lines of the run that
 * never stopped.
 *
 *   equal_test files <system dir> <work dir> <case>   write the BIOS files and the games
 *   equal_test run <case> <system dir> <work dir> <frames> <trace> [-s <frame> <state>]... [-n]
 *   equal_test load <case> <system dir> <work dir> <frames> <trace> <frame> <state> <warm-up>
 *   equal_test diff <state> <state>                   the fields that differ
 *   equal_test size <state>                           what the 4 MB hold
 *
 * run:  -s keeps the state after <frame> frames; -n never serializes (no state in the trace), to
 *       show that taking a state changes nothing.
 * load: plays <warm-up> frames with other buttons, loads the state and compares every frame from
 *       <frame> to <frames> with the trace.
 *
 * The program in the cartridges is one long random walk over the hardware: every value it reads
 * back (status and data of the VDP, PSG, SCC, clock, controllers, keyboard, disk, the R register,
 * the flags of the Z80) goes into the seed of its random numbers, so one different bit anywhere
 * changes everything it does afterwards.
 *
 * Run by tests/bluemsx/equal_test.sh in the builder images; see docs/LUME-LINK.md. */
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "libretro.h"

static void die(const char *what)
{
	fprintf(stderr, "equal_test: %s\n", what);
	exit(2);
}

/* ---- a very small assembler ---------------------------------------------- */

static unsigned char image[0x20000];
static int at, origin;			/* offset in the image, address of its first byte */
static int label_at[128];
static struct { int where, label, relative; } fixups[512];
static int fixup_count;

static void emit(const unsigned char *bytes, int count)
{
	memcpy(image + at, bytes, count);
	at += count;
}
#define E(...) emit((const unsigned char[]){ __VA_ARGS__ }, sizeof((const unsigned char[]){ __VA_ARGS__ }))
#define W(value) ((value) & 0xFF), ((value) >> 8 & 0xFF)

static void L(int label) { label_at[label] = origin + at; }
static void fixup(int label, int relative)
{
	fixups[fixup_count].where = at;
	fixups[fixup_count].label = label;
	fixups[fixup_count++].relative = relative;
	at += relative ? 1 : 2;
}
static void ABS(int opcode, int label) { E(opcode); fixup(label, 0); }	/* opcode nn */
static void REL(int opcode, int label) { E(opcode); fixup(label, 1); }	/* opcode e */
static void WORD(int label) { fixup(label, 0); }

static void begin(int org)
{
	memset(image, 0, sizeof(image));
	memset(label_at, 0, sizeof(label_at));
	origin = org;
	at = fixup_count = 0;
}

static void link_labels(void)
{
	int n;

	for (n = 0; n < fixup_count; n++) {
		int target = label_at[fixups[n].label], where = fixups[n].where;

		if (!target)
			die("undefined label");
		if (fixups[n].relative) {
			int distance = target - (origin + where + 1);

			if (distance < -128 || distance > 127)
				die("relative jump out of range");
			image[where] = distance;
		} else {
			image[where] = target & 0xFF;
			image[where + 1] = target >> 8;
		}
	}
}

/* ---- the program ----------------------------------------------------------- */

enum { MSX1, MSX2, MSX2P, COLECO };	/* the VDP and the ports */

/* in the RAM of the machine, from its base */
#define MAGIC "LUMEEQUA"
#define SEED 0x10
#define TICKS 0x12
#define ROUNDS 0x14	/* 16 bits: rounds of the main loop */
#define INPUTS 0x18	/* the last controllers read */
#define COVERED 0x20	/* one byte per action, 1 when it ran */
#define SCRATCH 0x40
#define COPY 0x80
#define ACTIONS 16

enum {
	NONE, START, RND, MIX, MIX1, MAIN, ROUND, WAIT, WAITED, ACTION, TABLE, REGS, TICK, KEYI, MAGIC_TEXT,
	PSG, PSG1, PSG2, JOY, KEY, VRAMW, VRAMW1, VRAMR, VRAMR1, VDPREG, STATUS, SCCHIP, SCC1, FM, CLOCK, CLOCK1,
	CMD, CMD1, CMD2, PALETTE, CPU, CPU1, DELAY, DELAY1, BLOCK, BLOCK1, SN, SN1, DISK, DISK1, DISK2, DISK3,
	DISK4, DISK5, DISK6, IDLE,
};

struct vdp_register { unsigned char number, mask, set; };
static const struct vdp_register registers_msx1[16] = {
	{ 0, 0x02, 0 }, { 1, 0x1B, 0xE0 }, { 2, 0x0F, 0 }, { 3, 0xFF, 0 }, { 4, 0x07, 0 }, { 5, 0x7F, 0 },
	{ 6, 0x07, 0 }, { 7, 0xFF, 0 }, { 0, 0x02, 0 }, { 1, 0x5B, 0xA0 }, { 2, 0x0F, 0 }, { 3, 0xFF, 0x9F },
	{ 4, 0x07, 3 }, { 5, 0x7F, 0 }, { 1, 0x03, 0xE0 }, { 7, 0xFF, 0 },
};
static const struct vdp_register registers_msx2[32] = {
	{ 0, 0x1E, 0 }, { 1, 0x1B, 0xE0 }, { 2, 0x7F, 0 }, { 3, 0xFF, 0 }, { 4, 0x3F, 0 }, { 5, 0xFF, 0 },
	{ 6, 0x3F, 0 }, { 7, 0xFF, 0 }, { 8, 0x23, 8 }, { 9, 0x8E, 0 }, { 10, 0x07, 0 }, { 11, 0x03, 0 },
	{ 12, 0xFF, 0 }, { 13, 0xFF, 0 }, { 14, 0x07, 0 }, { 18, 0xFF, 0 }, { 19, 0xFF, 0 }, { 20, 0xFF, 0 },
	{ 21, 0x3F, 0 }, { 22, 0x3F, 0 }, { 23, 0xFF, 0 }, { 0, 0x1E, 0 }, { 0, 0x0E, 0x10 }, { 1, 0x43, 0xA0 },
	{ 2, 0x60, 0x1F }, { 23, 0xFF, 0 }, { 19, 0x7F, 0 }, { 14, 0x07, 0 },
	/* the V9958 only; the V9938 has nothing there */
	{ 25, 0x5F, 0 }, { 26, 0x3F, 0 }, { 27, 0x07, 0 }, { 25, 0x5B, 0 },
};

/* The random walk, at `org`; `disk`: page 1 has the Philips disk interface, not the cartridge. */
static void program(int org, int kind, int base, bool disk)
{
	static const int msx[ACTIONS] = { PSG, PSG, JOY, KEY, VRAMW, VRAMR, VDPREG, STATUS, SCCHIP, FM, CLOCK,
					  CMD, DELAY, CPU, PALETTE, BLOCK };
	static const int coleco[ACTIONS] = { SN, SN, SN, JOY, JOY, VRAMW, VRAMW, VRAMR, VDPREG, VDPREG, STATUS,
					     DELAY, CPU, CPU, BLOCK, SN };
	const int data = kind == COLECO ? 0xBE : 0x98, control = data + 1;
	const bool v99x8 = kind == MSX2 || kind == MSX2P;
	const struct vdp_register *table = v99x8 ? registers_msx2 : registers_msx1;
	const int table_size = v99x8 ? 32 : 16;
	int n;

	begin(org);
	L(START);
	E(0xF3);					/* di */
	ABS(0x21, MAGIC_TEXT);				/* ld hl,magic */
	E(0x11, W(base), 0x01, W(8), 0xED, 0xB0);	/* ld de,base ; ld bc,8 ; ldir */
	E(0x21, W(base + SEED + 2), 0x06, 0x2E);	/* clear the variables */
	E(0x36, 0x00, 0x23, 0x10, 0xFB);		/* ld (hl),0 ; inc hl ; djnz */
	E(0x21, W(0x5A17), 0x22, W(base + SEED));
	if (kind != COLECO) {
		if (!disk)				/* page 2 is the slot of page 1: the SCC */
			E(0xDB, 0xA8, 0x47, 0xE6, 0x0C, 0x87, 0x87, 0x4F, 0x78, 0xE6, 0xCF, 0xB1, 0xD3, 0xA8);
		/* the hooks of C-BIOS; our own BIOS files count the ticks themselves */
		E(0x3E, 0xC3, 0x32, W(0xFD9F), 0x32, W(0xFD9A));
		ABS(0x21, TICK);
		E(0x22, W(0xFDA0));
		ABS(0x21, KEYI);
		E(0x22, W(0xFD9B));
	}
	for (n = 7; n >= 0; n--) {			/* a picture, and the interrupt of the frame */
		static const unsigned char first[8] = { 0x00, 0xE2, 0x06, 0x9F, 0x03, 0x36, 0x07, 0xF4 };

		E(0x3E, first[n], 0xD3, control, 0x3E, 0x80 | n, 0xD3, control);
	}
	if (kind != COLECO)
		E(0xFB);				/* ei */

	L(MAIN);
	E(0x06, 24);					/* ld b,24 */
	L(ROUND);
	E(0xC5);
	ABS(0xCD, ACTION);
	E(0xC1);
	REL(0x10, ROUND);
	E(0x21, W(base + TICKS), 0x4E, 0x11, W(0x0C00));	/* wait for a tick, but not for ever */
	L(WAIT);
	E(0x7E, 0xB9);					/* ld a,(hl) ; cp c */
	REL(0x20, WAITED);
	E(0x1B, 0x7A, 0xB3);				/* dec de ; ld a,d ; or e */
	REL(0x20, WAIT);
	L(WAITED);
	E(0x7B);					/* ld a,e: how long it took */
	ABS(0xCD, MIX);
	E(0x2A, W(base + ROUNDS), 0x23, 0x22, W(base + ROUNDS));
	ABS(0xC3, MAIN);

	L(ACTION);
	ABS(0xCD, RND);
	E(0xE6, ACTIONS - 1, 0x5F, 0x16, 0x00);		/* and 15 ; ld e,a ; ld d,0 */
	E(0x21, W(base + COVERED), 0x19, 0x36, 0x01);	/* add hl,de ; ld (hl),1 */
	ABS(0x21, TABLE);
	E(0x19, 0x19, 0x7E, 0x23, 0x66, 0x6F, 0xE9);	/* jp (table + 2 * de) */

	L(RND);						/* a 16-bit xorshift; a, and only a, changes */
	E(0xE5, 0x2A, W(base + SEED), 0x7C, 0x1F, 0x7D, 0x1F, 0xAC, 0x67, 0x7D, 0x1F, 0x7C, 0x1F, 0xAD, 0x6F,
	  0xAC, 0x67, 0x22, W(base + SEED), 0xE1, 0xC9);
	L(MIX);						/* a goes into the seed, which is never 0 */
	E(0xE5, 0x2A, W(base + SEED), 0xAD, 0x6F, 0xB4);
	REL(0x20, MIX1);
	E(0x2C);
	L(MIX1);
	E(0x22, W(base + SEED), 0xE1);
	REL(0x18, RND);

	L(TICK);
	E(0xF5, 0xE5, 0x21, W(base + TICKS), 0x34, 0xE1, 0xF1, 0xC9);
	L(KEYI);					/* the line interrupt ends when S#1 is read */
	if (v99x8)
		E(0x3E, 0x01, 0xD3, control, 0x3E, 0x8F, 0xD3, control, 0xDB, control, 0xAF, 0xD3, control,
		  0x3E, 0x8F, 0xD3, control);
	E(0xC9);

	L(VRAMW);
	E(0xF3);
	ABS(0xCD, RND);
	E(0xD3, control);
	ABS(0xCD, RND);
	E(0xE6, 0x3F, 0xF6, 0x40, 0xD3, control, 0x06, 32);
	L(VRAMW1);
	ABS(0xCD, RND);
	E(0xD3, data);
	REL(0x10, VRAMW1);
	E(0xFB, 0xC9);

	L(VRAMR);
	E(0xF3);
	ABS(0xCD, RND);
	E(0xD3, control);
	ABS(0xCD, RND);
	E(0xE6, 0x3F, 0xD3, control, 0x06, 8);
	L(VRAMR1);
	E(0xDB, data);
	ABS(0xCD, MIX);
	REL(0x10, VRAMR1);
	E(0xFB, 0xC9);

	L(VDPREG);
	ABS(0xCD, RND);
	E(0xE6, table_size - 1, 0x6F, 0x26, 0x00, 0x5D, 0x54, 0x29, 0x19);	/* hl = 3 * a */
	ABS(0x11, REGS);
	E(0x19, 0x4E, 0x23);				/* add hl,de ; ld c,(hl) ; inc hl */
	ABS(0xCD, RND);
	E(0xA6, 0x23, 0xB6, 0xF3, 0xD3, control);	/* and (hl) ; inc hl ; or (hl) ; di ; out */
	E(0x79, 0xF6, 0x80, 0xD3, control, 0xFB, 0xC9);

	L(STATUS);
	E(0xF3);
	if (v99x8) {
		ABS(0xCD, RND);
		E(0xE6, 0x0F, 0xD3, control, 0x3E, 0x8F, 0xD3, control, 0xDB, control, 0x4F, 0xAF, 0xD3, control,
		  0x3E, 0x8F, 0xD3, control, 0x79);
	} else
		E(0xDB, control);
	E(0xFB);
	ABS(0xC3, MIX);

	L(CPU);						/* arithmetic, and every flag into the seed */
	E(0x06, 8);
	L(CPU1);
	ABS(0xCD, RND);
	E(0x4F);
	ABS(0xCD, RND);
	E(0x5F, 0x79, 0x83, 0x89, 0x27, 0xF5, 0xE1, 0x7D);	/* add a,e ; adc a,c ; daa ; the flags */
	ABS(0xCD, MIX);
	E(0x79, 0x93, 0x9B, 0x27, 0xF5, 0xE1, 0x7D);	/* sub e ; sbc a,e ; daa */
	ABS(0xCD, MIX);
	E(0x21, W(base + SCRATCH), 0x79, 0xED, 0x6F, 0xCB, 0x13, 0xCB, 0x19, 0xCB, 0x6E, 0xF5, 0xE1, 0x7D);
	ABS(0xCD, MIX);					/* rld ; rl e ; rr c ; bit 5,(hl) */
	E(0x60, 0x6B, 0x53, 0x59, 0xED, 0x5A, 0xED, 0x52, 0xF5, 0xE1, 0x7D);	/* adc hl,de ; sbc hl,de */
	ABS(0xCD, MIX);
	REL(0x10, CPU1);
	E(0xC9);

	L(DELAY);					/* and then the R register */
	ABS(0xCD, RND);
	E(0x47);
	L(DELAY1);
	REL(0x10, DELAY1);
	E(0xED, 0x5F);
	ABS(0xC3, MIX);

	L(BLOCK);					/* ldir from the ROM, then a sum */
	ABS(0xCD, RND);
	E(0x6F, 0x26, 0x00);
	ABS(0x11, START);
	E(0x19, 0x11, W(base + COPY), 0x01, W(64), 0xED, 0xB0, 0x21, W(base + COPY), 0x06, 64, 0xAF);
	L(BLOCK1);
	E(0x86, 0x07, 0x23);
	REL(0x10, BLOCK1);
	ABS(0xC3, MIX);

	if (kind == COLECO) {
		L(SN);
		E(0x06, 4);
		L(SN1);
		ABS(0xCD, RND);
		E(0xD3, 0xFF);
		REL(0x10, SN1);
		E(0xC9);
		L(JOY);					/* the keypads, then the sticks, of both */
		E(0x21, W(base + INPUTS));
		for (n = 0; n < 4; n++) {
			if (!(n & 1))
				E(0xD3, n ? 0xC0 : 0x80);
			E(0xDB, n & 1 ? 0xFF : 0xFC, 0x77, 0x23);
			ABS(0xCD, MIX);
		}
		E(0xC9);
	} else {
		L(PSG);					/* not the ports of the PSG, registers 14 and 15 */
		ABS(0xCD, RND);
		E(0x4F);
		ABS(0xCD, RND);
		E(0xE6, 0x0F, 0xFE, 0x0E, 0xD0, 0xF3, 0xD3, 0xA0, 0xFE, 0x07);
		REL(0x20, PSG1);
		E(0x79, 0xE6, 0x3F, 0xF6, 0x80, 0x4F);
		L(PSG1);
		E(0x79, 0xD3, 0xA1, 0xDB, 0xA2, 0xFB);
		ABS(0xC3, MIX);
		L(JOY);					/* both joystick ports */
		for (n = 0; n < 2; n++) {
			E(0xF3, 0x3E, 0x0F, 0xD3, 0xA0, 0x3E, n ? 0x4F : 0x0F, 0xD3, 0xA1, 0x3E, 0x0E, 0xD3, 0xA0,
			  0xDB, 0xA2, 0xFB, 0x32, W(base + INPUTS + n));
			ABS(0xCD, MIX);
		}
		E(0xC9);
		L(KEY);					/* a row of the keyboard, and the 1-bit sound */
		ABS(0xCD, RND);
		E(0xE6, 0x8F, 0xF3, 0xD3, 0xAA, 0xDB, 0xA9, 0xFB);
		ABS(0xC3, MIX);
		L(FM);
		ABS(0xCD, RND);
		E(0xE6, 0x3F, 0xD3, 0x7C);
		ABS(0xCD, RND);
		E(0xD3, 0x7D, 0xC9);
		L(CLOCK);
		if (v99x8) {	/* the S1985 behind the switched ports: its 16 bytes, colours and pattern */
			E(0x3E, 0xFE, 0xD3, 0x40);
			ABS(0xCD, RND);
			E(0xD3, 0x41, 0xDB, 0x42);
			ABS(0xCD, MIX);
			E(0xDB, 0x47);
			ABS(0xCD, MIX);
			E(0xD3, 0x42);
			ABS(0xCD, RND);
			E(0xD3, 0x46);
			ABS(0xCD, RND);
			E(0xD3, 0x47);
		}
		/* the clock: reads often, writes one time in eight */
		ABS(0xCD, RND);
		E(0xE6, 0x0F, 0xD3, 0xB4, 0xDB, 0xB5);
		ABS(0xCD, MIX);
		E(0x4F);
		ABS(0xCD, RND);
		E(0xE6, 0x07, 0xC0, 0x79, 0xE6, 0x0F, 0xD3, 0xB5, 0xC9);
		L(CMD);					/* a random command of the V9938, registers 32 to 46 */
		if (v99x8) {
			E(0xF3, 0x3E, 32, 0xD3, control, 0x3E, 0x91, 0xD3, control, 0x06, 15);
			L(CMD1);
			ABS(0xCD, RND);
			E(0xD3, 0x9B);
			REL(0x10, CMD1);
			E(0x3E, 0x80 | 44, 0xD3, control, 0x3E, 0x91, 0xD3, control, 0x06, 6);
			L(CMD2);
			ABS(0xCD, RND);
			E(0xD3, 0x9B);			/* the colours of a command that waits for them */
			REL(0x10, CMD2);
			E(0xFB);
		}
		E(0xC9);
		L(PALETTE);
		if (v99x8) {
			ABS(0xCD, RND);
			E(0xE6, 0x0F, 0xF3, 0xD3, control, 0x3E, 0x90, 0xD3, control);
			ABS(0xCD, RND);
			E(0xE6, 0x77, 0xD3, 0x9A);
			ABS(0xCD, RND);
			E(0xE6, 0x07, 0xD3, 0x9A, 0xFB);
		}
		E(0xC9);
		L(SCCHIP);
		if (disk) {
			/* the Philips interface: b = 0 seek, 1 and 2 read a sector, 3 write one */
			ABS(0xCD, RND);
			E(0xE6, 0x03, 0x47, 0xAF, 0x32, W(0x7FFC), 0x3E, 0x80, 0x32, W(0x7FFD));
			ABS(0xCD, RND);
			E(0xE6, 0x07, 0x3C, 0x32, W(0x7FFA), 0x78, 0xB7);
			REL(0x20, DISK1);
			ABS(0xCD, RND);
			E(0xE6, 0x0F, 0x32, W(0x7FFB), 0x3E, 0x10);	/* seek to a track */
			REL(0x18, DISK3);
			L(DISK1);
			E(0xFE, 0x03, 0x3E, 0x80);
			REL(0x20, DISK3);
			E(0x3E, 0xA0);
			L(DISK3);
			E(0x32, W(0x7FF8), 0x21, W(0x4000), 0x1E, 0x00);
			L(DISK4);
			E(0x3A, W(0x7FFF), 0xCB, 0x77);		/* the end of the command? */
			REL(0x28, DISK6);
			E(0xCB, 0x7F);				/* a byte? */
			REL(0x20, DISK5);
			E(0x78, 0xFE, 0x03);
			REL(0x28, DISK2);
			E(0x3A, W(0x7FFB), 0xAB, 0x07, 0x5F);
			REL(0x18, DISK5);
			L(DISK2);
			E(0x7D, 0x32, W(0x7FFB));
			L(DISK5);
			E(0x2B, 0x7C, 0xB5);
			REL(0x20, DISK4);
			L(DISK6);
			E(0x7B);
			ABS(0xCD, MIX);
			E(0x3A, W(0x7FF8));
			ABS(0xC3, MIX);
		} else {
			E(0x3E, 0x3F, 0x32, W(0x9000), 0x06, 12, 0x26, 0x98);
			L(SCC1);
			ABS(0xCD, RND);
			E(0x6F);
			ABS(0xCD, RND);
			E(0x77, 0x7E);			/* ld (hl),a ; ld a,(hl) */
			ABS(0xCD, MIX);
			REL(0x10, SCC1);
			E(0x3E, 0x1F, 0x32, W(0x988F), 0xC9);	/* the five channels on */
		}
	}

	L(TABLE);
	for (n = 0; n < ACTIONS; n++)
		WORD(kind == COLECO ? coleco[n] : msx[n]);
	L(REGS);
	for (n = 0; n < table_size; n++)
		E(table[n].number, table[n].mask, table[n].set);
	L(MAGIC_TEXT);
	emit((const unsigned char *)MAGIC, 8);
	link_labels();
}

/* ---- the files --------------------------------------------------------------- */

static const char *system_dir, *work_dir;

static void write_file(const void *data, size_t size, const char *format, ...)
{
	char path[512];
	va_list args;
	FILE *f;

	va_start(args, format);
	vsnprintf(path, sizeof(path), format, args);
	va_end(args);
	f = fopen(path, "wb");
	if (!f || fwrite(data, 1, size, f) != size || fclose(f))
		die(path);
}

/* A main ROM of our own: slots, interrupt, and the program (in the cartridge, or in this ROM when
 * page 1 has the disk interface). */
static void bios_file(const char *name, int kind, int ram_subslot, bool disk)
{
	static unsigned char rom[0x8000];
	const bool v99x8 = kind != MSX1;

	memset(rom, 0, sizeof(rom));
	if (disk) {
		program(0x1000, kind, 0xE000, true);
		memcpy(rom + 0x1000, image, at);
	}
	begin(0);
	E(0xF3, 0xC3, W(0x0100));
	at = 0x38;
	E(0xF5);					/* the interrupt: S#1, then S#0 */
	if (v99x8)
		E(0x3E, 0x01, 0xD3, 0x99, 0x3E, 0x8F, 0xD3, 0x99, 0xDB, 0x99, 0xAF, 0xD3, 0x99, 0x3E, 0x8F, 0xD3,
		  0x99);
	E(0xDB, 0x99, 0x07, 0x30, 0x06, 0xE5, 0x21, W(0xE000 + TICKS), 0x34, 0xE1, 0xF1, 0xFB, 0xC9);
	at = 0x100;
	E(0x3E, 0x82, 0xD3, 0xAB, 0x3E, disk ? 0xF8 : 0xD4, 0xD3, 0xA8);
	E(0x3E, ram_subslot * 0x55, 0x32, W(0xFFFF), 0x31, W(0xF000), 0xED, 0x56);
	if (disk)
		E(0xC3, W(0x1000));
	else
		E(0x2A, W(0x4002), 0xE9);
	memcpy(rom, image, 0x1000);
	write_file(rom, sizeof(rom), "%s/%s", system_dir, name);
}

static void write_files(bool in_disk_case)
{
	static const char *const names[] = { "msx1", "msx2", "msx2p" };
	static unsigned char rom[0x20000], disk[737280];
	unsigned n;

	for (n = 0; n < 3; n++) {
		program(0x4010, n, 0xE000, false);
		memset(rom, 0, sizeof(rom));
		for (int k = 0; k < (int)sizeof(rom); k++)
			rom[k] = k * 7 + (k >> 8);
		memcpy(rom, "AB\x10\x40\0\0\0\0\0\0\0\0\0\0\0\0", 16);
		memcpy(rom + 0x10, image, at);
		write_file(rom, sizeof(rom), "%s/%s.rom", work_dir, names[n]);
	}
	program(0x8010, COLECO, 0x7000, false);
	memset(rom, 0, sizeof(rom));
	memcpy(rom, "\x55\xAA\0\0\0\0\0\0\0\0\x10\x80", 12);
	memcpy(rom + 0x10, image, at);
	write_file(rom, 0x4000, "%s/coleco.col", work_dir);

	/* the ColecoVision BIOS: the vectors, and a jump to the game */
	begin(0);
	E(0xF3, 0x31, W(0x73F0), 0xC3, W(0x0070));
	at = 0x38;
	E(0xFB, 0xED, 0x4D);
	at = 0x66;
	E(0xC3, W(0x0080));
	at = 0x70;
	E(0x2A, W(0x800A), 0xE9);
	at = 0x80;
	E(0xF5, 0xDB, 0xBF, 0xE5, 0x21, W(0x7000 + TICKS), 0x34, 0xE1, 0xF1, 0xED, 0x45);
	write_file(image, 0x2000, "%s/coleco.rom", system_dir);

	bios_file("MSX2P.rom", MSX2P, 0, false);
	bios_file("MSX2.rom", MSX2, 2, false);
	bios_file("MSX.rom", MSX1, 0, in_disk_case);
	memset(rom, 0, sizeof(rom));
	write_file(rom, 0x4000, "%s/MSX2PEXT.rom", system_dir);
	write_file(rom, 0x4000, "%s/MSX2EXT.rom", system_dir);
	write_file(rom, 0x4000, "%s/MSX2PMUS.rom", system_dir);
	write_file(rom, 0x4000, "%s/PHILIPSDISK.rom", system_dir);
	for (n = 0; n < sizeof(disk); n++)
		disk[n] = n * 13 + (n >> 9);
	write_file(disk, sizeof(disk), "%s/disk.dsk", work_dir);
}

/* ---- the frontend --------------------------------------------------------------- */

static const struct test_case {
	const char *name, *machine, *game, *mapper;
	bool disk;
} cases[] = {
	{ "cbios-msx", "MSX - C-BIOS", "msx1.rom", "konami5", false },
	{ "cbios-msx2", "MSX2 - C-BIOS", "msx2.rom", "konami5", false },
	{ "cbios-msx2+", "MSX2+ - C-BIOS", "msx2p.rom", "konami5", false },
	{ "msx", "MSX", "msx1.rom", "konami5", false },
	{ "msx2", "MSX2", "msx2.rom", "konami5", false },
	{ "msx2+", "MSX2+", "msx2p.rom", "konami5", false },
	{ "coleco", "Auto", "coleco.col", "Auto", false },
	{ "msx-disk", "MSX", "disk.dsk", "Auto", true },
};
static const struct test_case *test;

static struct { const char *key, *value; } defaults[128];
static int default_count;
static uint64_t picture, sound;
static uint32_t script;		/* of the buttons of this frame */
static int16_t pads[2], stick[2][2];
static unsigned key_down;

static uint64_t hash(uint64_t h, const void *data, size_t size)
{
	const unsigned char *p = data;
	uint64_t word;

	for (; size >= 8; size -= 8, p += 8) {
		memcpy(&word, p, 8);
		h = (h ^ word) * 1099511628211ULL;
		h ^= h >> 29;
	}
	while (size--)
		h = (h ^ *p++) * 1099511628211ULL;
	return h;
}

static void logger(enum retro_log_level level, const char *format, ...)
{
	va_list args;

	if (level < RETRO_LOG_WARN)
		return;
	va_start(args, format);
	vfprintf(stderr, format, args);
	va_end(args);
}

static bool environment(unsigned cmd, void *data)
{
	int n;

	switch (cmd) {
	case RETRO_ENVIRONMENT_GET_SYSTEM_DIRECTORY:
		*(const char **)data = system_dir;
		return true;
	case RETRO_ENVIRONMENT_GET_SAVE_DIRECTORY:
		*(const char **)data = work_dir;
		return true;
	case RETRO_ENVIRONMENT_SET_PIXEL_FORMAT:
	case RETRO_ENVIRONMENT_GET_INPUT_BITMASKS:
		return true;
	case RETRO_ENVIRONMENT_GET_LOG_INTERFACE:
		((struct retro_log_callback *)data)->log = logger;
		return true;
	case RETRO_ENVIRONMENT_GET_CORE_OPTIONS_VERSION:
		*(unsigned *)data = 2;
		return true;
	case RETRO_ENVIRONMENT_SET_CORE_OPTIONS_V2_INTL: {
		const struct retro_core_option_v2_definition *o =
			((struct retro_core_options_v2_intl *)data)->us->definitions;

		for (default_count = 0; o->key && default_count < 128; o++, default_count++) {
			defaults[default_count].key = o->key;
			defaults[default_count].value = o->default_value;
		}
		return true;
	}
	case RETRO_ENVIRONMENT_GET_VARIABLE: {
		struct retro_variable *var = data;

		var->value = NULL;
		for (n = 0; n < default_count; n++)
			if (!strcmp(defaults[n].key, var->key))
				var->value = defaults[n].value;
		if (!strcmp(var->key, "bluemsx_msxtype"))
			var->value = test->machine;
		if (!strcmp(var->key, "bluemsx_cartmapper"))
			var->value = test->mapper;
		if (!strcmp(var->key, "bluemsx_rtc_source"))
			var->value = getenv("LUME_HOST_CLOCK") ? "host clock" : "fixed epoch";
		return var->value != NULL;
	}
	case RETRO_ENVIRONMENT_GET_VARIABLE_UPDATE:
		*(bool *)data = false;
		return true;
	}
	return false;
}

static const char *picture_file;

static void video(const void *data, unsigned width, unsigned height, size_t pitch)
{
	unsigned y, x;

	picture = hash(1469598103934665603ULL, &width, sizeof(width));
	picture = hash(picture, &height, sizeof(height));
	for (y = 0; data && y < height; y++)
		picture = hash(picture, (const char *)data + y * pitch, width * 2);
	if (picture_file) {		/* a PPM of this frame, for a look at it */
		FILE *f = fopen(picture_file, "wb");

		if (!f)
			die(picture_file);
		fprintf(f, "P6 %u %u 255\n", width, height);
		for (y = 0; y < height; y++)
			for (x = 0; x < width; x++) {
				unsigned c = ((const uint16_t *)((const char *)data + y * pitch))[x];

				fputc(c >> 11 << 3, f);
				fputc((c >> 5 & 63) << 2, f);
				fputc((c & 31) << 3, f);
			}
		fclose(f);
		picture_file = NULL;
	}
}

static unsigned long samples;
static int loudest;

static size_t audio(const int16_t *data, size_t frames)
{
	size_t n;

	sound = hash(sound, data, frames * 4);
	samples += frames;
	for (n = 0; n < frames * 2; n++)
		if (abs(data[n]) > loudest)
			loudest = abs(data[n]);
	return frames;
}
static void poll(void) { }

static int16_t input(unsigned port, unsigned device, unsigned index, unsigned id)
{
	if (device == RETRO_DEVICE_KEYBOARD)
		return port == 0 && id && id == key_down;
	if (port > 1)
		return 0;
	if (device == RETRO_DEVICE_JOYPAD)
		return id == RETRO_DEVICE_ID_JOYPAD_MASK ? pads[port] : (pads[port] >> id) & 1;
	if (device == RETRO_DEVICE_ANALOG)
		return index == RETRO_DEVICE_INDEX_ANALOG_RIGHT ? stick[port][id & 1] : 0;
	return 0;
}

/* the buttons of a frame depend on its number and on the player only: held for 7 (player 1) and 5
 * frames. Not Select on the MSX: it opens the on-screen keyboard, which is outside the state. */
static void press(uint32_t frame)
{
	static const unsigned keys[4] = { 0, RETROK_a, RETROK_SPACE, RETROK_7 };
	int port;

	for (port = 0; port < 2; port++) {
		script = (frame / (port ? 5 : 7) + 1) * 2654435761u ^ (port ? 0x9E3779B9u : 0);
		script ^= script >> 15;
		script *= 2246822519u;
		script ^= script >> 13;
		pads[port] = script & (script >> 16) & ~(1 << RETRO_DEVICE_ID_JOYPAD_SELECT);
		stick[port][0] = script >> 28 == 1 ? 32767 : 0;
		stick[port][1] = script >> 28 == 2 ? -32767 : 0;
	}
	key_down = keys[script >> 9 & 3];
}

static void open_game(void)
{
	static char path[512];
	struct retro_game_info info = { path, NULL, 0, NULL };

	snprintf(path, sizeof(path), "%s/%s", work_dir, test->game);
	retro_set_environment(environment);
	retro_set_video_refresh(video);
	retro_set_audio_sample_batch(audio);
	retro_set_input_poll(poll);
	retro_set_input_state(input);
	retro_init();
	if (!retro_load_game(&info))
		die("the game does not load");
	retro_set_controller_port_device(0, RETRO_DEVICE_JOYPAD);
	retro_set_controller_port_device(1, RETRO_DEVICE_JOYPAD);
}

static void frame(uint32_t number)
{
	press(number);
	sound = 1469598103934665603ULL;
	retro_run();
}

/* ---- save states ------------------------------------------------------------------ */

#define STATE (1 << 22)
#define NAME 32		/* of the name of a section */
#define HALF_DRAWN 5	/* frames with a wrong line that a load may leave */

static unsigned word(const unsigned char *p)
{
	unsigned value;

	memcpy(&value, p, 4);
	return value;
}

static bool is_date(const unsigned char *section)
{
	return !strncmp((const char *)section, "date.txt", 8);	/* the time of day of the host */
}

/* the last picture; the hash of the picture covers what is shown of it */
static bool is_picture(const unsigned char *section)
{
	return !strncmp((const char *)section, "framebuffer", 11);
}

static size_t state_used(const unsigned char *state)
{
	const unsigned char *p = state + 4;
	unsigned count = word(state);

	while (count--)
		p += NAME + 4 + word(p + NAME);
	return p - state;
}

/* the bytes after the name of a section are not cleared by the core: the hash stops at the 0 */
static uint64_t state_hash(const unsigned char *state)
{
	const unsigned char *p = state + 4;
	unsigned count = word(state), size;
	uint64_t h = 1469598103934665603ULL;

	for (; count--; p += NAME + 4 + size) {
		size = word(p + NAME);
		if (is_date(p) || is_picture(p))
			continue;
		h = hash(h, p, strlen((const char *)p));
		h = hash(h, p + NAME, size + 4);
	}
	return h;
}

static unsigned char *state_buffer(void)
{
	static unsigned char *state;

	if (!state)
		state = malloc(STATE);
	if (!state)
		die("no memory");
	return state;
}

static const unsigned char *take_state(void)
{
	unsigned char *state = state_buffer();

	memset(state, 0, 4);
	if (retro_serialize_size() != STATE || !retro_serialize(state, STATE))
		die("no save state");
	return state;
}

static void read_state(const char *path, unsigned char *state)
{
	FILE *f = fopen(path, "rb");

	memset(state, 0, STATE);
	if (!f || !fread(state, 1, STATE, f))
		die(path);
	fclose(f);
}

static void size_report(const char *path)
{
	unsigned char *state = state_buffer();
	const unsigned char *p = state + 4;
	unsigned count, size;

	read_state(path, state);
	for (count = word(state); count--; p += NAME + 4 + size) {
		size = word(p + NAME);
		if (size >= 4096)
			printf("  %-24s %7u bytes\n", (const char *)p, size);
	}
	printf("%s: %u sections, %zu of %d bytes used\n", path, word(state), state_used(state), STATE);
}

/* the sections are lists of tag (a hash of its name), length and data */
static const unsigned char *find_section(const unsigned char *state, const char *name)
{
	const unsigned char *p = state + 4;
	unsigned count = word(state);

	for (; count--; p += NAME + 4 + word(p + NAME))
		if (!strcmp((const char *)p, name))
			return p;
	return NULL;
}

static const unsigned char *find_field(const unsigned char *section, unsigned tag)
{
	const unsigned char *x = section + NAME + 4, *end = x + word(section + NAME);

	for (; x + 8 <= end && word(x + 4) <= (size_t)(end - x) - 8; x += 8 + (word(x + 4) + 3) / 4 * 4)
		if (word(x) == tag)
			return x;
	return NULL;
}

static int diff(const char *path_a, const char *path_b)
{
	unsigned char *a = state_buffer(), *b = malloc(STATE);
	const unsigned char *p = a + 4, *q;
	unsigned count, size, only = 0;
	int fields = 0;

	read_state(path_a, a);
	read_state(path_b, b);
	for (count = word(a); count--; p += NAME + 4 + size) {
		const unsigned char *x = p + NAME + 4, *end;

		size = word(p + NAME);
		end = x + size;
		if (is_date(p))
			continue;
		q = find_section(b, (const char *)p);
		if (!q) {
			printf("%s: only in the first\n", p);
			only++;
			continue;
		}
		if (size == word(q + NAME) && !memcmp(x, q + NAME + 4, size))
			continue;		/* a file as it is, without tags, is only ever here */
		for (; x + 8 <= end && word(x + 4) <= (size_t)(end - x) - 8; x += 8 + (word(x + 4) + 3) / 4 * 4) {
			const unsigned char *y = find_field(q, word(x));
			unsigned length = word(x + 4), other = y ? word(y + 4) : 0, n, bytes = 0, first = 0;

			if (!y) {
				printf("%s: tag %08x, only in the first\n", p, word(x));
				only++;
				continue;
			}
			for (n = 0; n < length && n < other; n++)
				if (x[8 + n] != y[8 + n] && !bytes++)
					first = n;
			if (!bytes && length == other)
				continue;
			fields++;
			printf("%s: tag %08x, %u and %u bytes, %u differ from byte %u", p, word(x), length, other,
			       bytes, first);
			if (length == 4)
				printf(" (%08x, %08x)", word(x + 8), word(y + 8));
			putchar('\n');
		}
	}
	printf("%d field(s) differ, %u only in the first\n", fields, only);
	return fields || only;
}

/* ---- the runs ----------------------------------------------------------------------- */

/* proof that the program did its work: which actions ran, and the machine still runs */
static void check_program(void)
{
	const unsigned char *ram = retro_get_memory_data(RETRO_MEMORY_SYSTEM_RAM);
	size_t size = retro_get_memory_size(RETRO_MEMORY_SYSTEM_RAM), k;
	unsigned before, n, covered = 0;

	for (k = 0; ram && k + 0x100 <= size && memcmp(ram + k, MAGIC, 8); k++)
		;
	if (!ram || k + 0x100 > size)
		die("the program of the test does not run");
	ram += k;
	for (n = 0; n < ACTIONS; n++)
		covered += ram[COVERED + n] == 1;
	before = ram[ROUNDS] | ram[ROUNDS + 1] << 8;
	printf("%s: %u rounds, %u of %d actions, %lu samples, loudest %d\n", test->name, before, covered, ACTIONS,
	       samples, loudest);
	if (before < 100 || covered != ACTIONS || !loudest)
		die("the program of the test did not do its work");
}

#define EVERY 10	/* frames between two states in the trace */

static void run(int argc, char **argv)
{
	uint32_t frames = atoi(argv[5]), n;
	FILE *trace = fopen(argv[6], "w");
	bool states = true;
	int k;

	if (!trace)
		die(argv[6]);
	for (k = 7; k < argc; k++)
		if (!strcmp(argv[k], "-n"))
			states = false;
	open_game();
	for (n = 0; n < frames; n++) {
		uint64_t state = 0;

		if (getenv("LUME_PICTURE") && n == frames - 1)
			picture_file = getenv("LUME_PICTURE");
		frame(n);
		if (states && (n + 1) % EVERY == 0)
			state = state_hash(take_state());
		fprintf(trace, "%u %016llx %016llx %016llx\n", n + 1, (unsigned long long)picture,
			(unsigned long long)sound, (unsigned long long)state);
		for (k = 7; k + 2 < argc; k++)
			if (!strcmp(argv[k], "-s") && (uint32_t)atoi(argv[k + 1]) == n + 1) {
				const unsigned char *s = take_state();

				write_file(s, state_used(s), "%s", argv[k + 2]);
			}
	}
	if (fclose(trace))
		die(argv[6]);
	check_program();
}

static int load(char **argv)
{
	uint32_t frames = atoi(argv[5]), start = atoi(argv[7]), warm = atoi(argv[9]), n;
	unsigned long long want[3], have[3];
	unsigned wrong[3] = { 0 }, first[3] = { 0 }, number;
	bool failed;
	static unsigned char *state;
	FILE *trace = fopen(argv[6], "r");
	int k;

	if (!trace)
		die(argv[6]);
	open_game();
	for (n = 0; n < warm; n++)
		frame(n + 100003);	/* other buttons */
	state = malloc(STATE);
	read_state(argv[8], state);
	if (!retro_unserialize(state, STATE))
		die("the state does not load");
	while (fscanf(trace, "%u %llx %llx %llx", &number, &want[0], &want[1], &want[2]) == 4) {
		if (number <= start || number > frames)
			continue;
		frame(number - 1);
		have[0] = picture;
		have[1] = sound;
		have[2] = want[2] ? state_hash(take_state()) : 0;
		for (k = 0; k < 3; k++)
			if (want[k] != have[k] && !wrong[k]++)
				first[k] = number;
		if (number == frames && getenv("LUME_END")) {
			const unsigned char *s = take_state();

			write_file(s, state_used(s), "%s", getenv("LUME_END"));
		}
	}
	fclose(trace);
	/* the renderer keeps where it is in a line, for each screen mode, outside the state: a line of
	 * a frame can be wrong after a load. No program can see it, so a few frames are not an error. */
	failed = wrong[0] > HALF_DRAWN || wrong[1] || wrong[2];
	printf("%s %s warm-up %u:", failed ? "FAIL" : "ok  ", argv[8], warm);
	printf(" picture %u (%u), sound %u (%u), state %u (%u) of %u frames differ (first)\n", wrong[0], first[0],
	       wrong[1], first[1], wrong[2], first[2], frames - start);
	return failed;
}

int main(int argc, char **argv)
{
	unsigned n;
	int status = 0;

	if (argc == 5 && !strcmp(argv[1], "files")) {
		system_dir = argv[2];
		work_dir = argv[3];
		write_files(!strcmp(argv[4], "msx-disk"));
		return 0;
	}
	if (argc == 4 && !strcmp(argv[1], "diff"))
		return diff(argv[2], argv[3]);
	if (argc == 3 && !strcmp(argv[1], "size")) {
		size_report(argv[2]);
		return 0;
	}
	if (argc < 7 || (strcmp(argv[1], "run") && (strcmp(argv[1], "load") || argc != 10)))
		die("wrong arguments, see the head of equal_test.c");
	for (n = 0; n < sizeof(cases) / sizeof(cases[0]); n++)
		if (!strcmp(cases[n].name, argv[2]))
			test = &cases[n];
	if (!test)
		die("no such case");
	system_dir = argv[3];
	work_dir = argv[4];
	if (!strcmp(argv[1], "run"))
		run(argc, argv);
	else
		status = load(argv);
	retro_unload_game();
	retro_deinit();
	return status;
}
