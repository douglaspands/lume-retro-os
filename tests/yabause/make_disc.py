"""Writes a small Saturn disc image (.iso) to test the core with, made only of code of this file.

usage: make_disc.py FILE.iso [--seed N] [--audio] [--trace]
                    [--blocks N] [--loops N] [--length N] [--changes [KIND]] [--waits]

It needs no BIOS: the core's built-in one starts it (yabause_force_hle_bios=enabled).
With --audio it writes FILE.cue and FILE.bin instead: the same data track and a CD audio track
(a tone), which the program plays.

Every frame, in the vertical blank, both SH-2 run the same blocks of random instructions, each on
its own data, and fold every register into it: a wrong result of one instruction stays in RAM until
the end. The first SH-2 also rewrites the code it calls, moves two polygons and a textured sprite
over a bitmap and changes the pitch of a tone. All the work ends before the frame does, so the RAM
of two runs can be compared frame by frame.

With --trace every block also leaves its results in a list, for runs of a few frames, and
trace_diff.py names the first block that two runs did differently.

With --changes the disc is another test: every frame changes one random thing that a picture is made
from, or nothing at all, or writes the value that is already there. The VRAM with its tables, the
colors, the registers of the VDP2 (in the vertical blank or in the middle of the picture), the size,
interlace, the display off, the VDP1's list, mode and framebuffer changes. A core that leaves out
pictures it takes for the same must show what a core that draws all of them shows. Two kinds aim at
what the others hide: "vdp1" changes only the VDP1 (for a state loaded over another picture), and
"cells" only the table of the vertical cell scroll, in the middle of the picture that reads it.

With --waits half of the blocks are loops that wait for a hardware register and give up after a number
of turns, counted up or down, with the counter near its ends as well. A core that passes over turns must
leave the same counters, at the same moment, as one that runs them all.
"""

import argparse
import math
import random
import struct

LOAD = 0x06004000
SLAVE_ENTRY = 0x06000250
MASTER_DATA, SLAVE_DATA = 0x06030000, 0x06040000
SHARED = 0x26050000  # not cached: frame number asked, frame number done by the slave
FRAMES = 0x06050010
TRACE = {MASTER_DATA: 0x06060000, SLAVE_DATA: 0x060A0000}
TRACE_NAMES = [f"r{i}" for i in range(8)] + ["MACH", "MACL", "SR", "data"]
TRACE_WORDS = len(TRACE_NAMES)

NM = {  # 0xFnmF
    "mov": 0x6003, "add": 0x300C, "addc": 0x300E, "addv": 0x300F, "sub": 0x3008, "subc": 0x300A,
    "subv": 0x300B, "and": 0x2009, "or": 0x200B, "xor": 0x200A, "tst": 0x2008, "not": 0x6007,
    "neg": 0x600B, "negc": 0x600A, "cmpeq": 0x3000, "cmphs": 0x3002, "cmpge": 0x3003,
    "cmphi": 0x3006, "cmpgt": 0x3007, "cmpstr": 0x200C, "xtrct": 0x200D, "swapb": 0x6008,
    "swapw": 0x6009, "extub": 0x600C, "extuw": 0x600D, "extsb": 0x600E, "extsw": 0x600F,
    "mull": 0x0007, "mulsw": 0x200F, "muluw": 0x200E, "dmuls": 0x300D, "dmulu": 0x3005,
    "div0s": 0x2007, "div1": 0x3004}
N = {"shll": 0x4000, "shlr": 0x4001, "shal": 0x4020, "shar": 0x4021, "rotl": 0x4004,
     "rotr": 0x4005, "rotcl": 0x4024, "rotcr": 0x4025, "shll2": 0x4008, "shll8": 0x4018,
     "shll16": 0x4028, "shlr2": 0x4009, "shlr8": 0x4019, "shlr16": 0x4029, "movt": 0x0029,
     "dt": 0x4010, "cmppz": 0x4011, "cmppl": 0x4015, "stsmach": 0x000A, "stsmacl": 0x001A}
FIXED = {"clrt": 0x0008, "sett": 0x0018, "div0u": 0x0019, "clrmac": 0x0028, "nop": 0x0009}


def nm(name, n, m):
    return NM[name] | n << 8 | m << 4


class Program:
    def __init__(self):
        self.words, self.labels, self.fixes, self.pool = [], {}, [], []

    def here(self):
        return LOAD + 2 * len(self.words)

    def label(self, name):
        self.labels[name] = self.here()

    def op(self, *words):
        self.words += words

    def load(self, reg, value):
        """mov.l =value,reg; value may be a label."""
        self.pool.append((len(self.words), value))
        self.op(0xD000 | reg << 8)

    def branch(self, opcode, name):
        """bt/bf/bt.s/bf.s (8 bits) or bra/bsr (12 bits) to a label"""
        self.fixes.append((len(self.words), name))
        self.op(opcode)

    def flush(self):
        """The constants, after a point the code never runs through."""
        if len(self.words) % 2:
            self.op(FIXED["nop"])
        for at, value in self.pool:
            disp = (len(self.words) - (at + 2 & ~1)) // 2
            assert 0 <= disp < 256
            self.words[at] |= disp
            self.fixes.append((len(self.words), value))
            self.op(0, 0)
        self.pool = []

    def table(self, values):
        for value in values:
            self.fixes.append((len(self.words), value))
            self.op(0, 0)

    def bytes(self):
        words = list(self.words)
        for at, value in self.fixes:
            target = self.labels[value] if isinstance(value, str) else value
            if words[at] == 0:
                words[at], words[at + 1] = target >> 16, target & 0xFFFF
                continue
            disp = (target - (LOAD + 2 * at + 4)) // 2
            bits = 12 if words[at] >> 12 in (0xA, 0xB) else 8
            assert -(1 << bits - 1) <= disp < 1 << bits - 1, value
            words[at] |= disp & (1 << bits) - 1
        return b"".join(struct.pack(">H", w) for w in words)


def random_alu(rng):
    """One instruction on r0-r7 without memory."""
    n, m = rng.randrange(8), rng.randrange(8)
    kind = rng.random()
    if kind < 0.60:
        return nm(rng.choice(list(NM)), n, m)
    if kind < 0.80:
        return N[rng.choice(list(N))] | n << 8
    if kind < 0.84:
        return rng.choice(list(FIXED.values()))
    if kind < 0.92:
        return rng.choice((0x7000, 0xE000)) | n << 8 | rng.randrange(256)
    return rng.choice((0xC900, 0xCB00, 0xCA00, 0xC800, 0x8800)) | rng.randrange(256)


def keep_results(p):
    """The end of a block: every register into the results at r11."""
    p.op(0x0C29)  # movt r12
    for r in range(8):
        # r12 (T, then the previous result) + rr + old, rotated
        p.op(nm("add", 12, r), 0x59B0 | r, nm("add", 12, 9), 0x4C04, 0x1BC0 | r)
    p.op(0x0C0A, 0x1BC8, 0x0C1A, 0x000B, 0x1BC9)  # MACH, MACL; rts, the last store in its slot
    p.flush()


def random_block(p, rng, length=48):
    """r8: data of this CPU, r11: its results. Uses r0-r7, r9, r10 and r12."""
    for r in range(8):
        p.op(0x50B0 | r << 8 | r)  # mov.l @(r*4,r11),rr
    for _ in range(length):
        kind = rng.random()
        n, d = rng.randrange(8), rng.randrange(16)
        if kind < 0.62:
            p.op(random_alu(rng))
        elif kind < 0.68:
            p.op(0x1800 | n << 4 | d)                               # mov.l rn,@(d,r8)
        elif kind < 0.74:
            p.op(0x5080 | n << 8 | d)                               # mov.l @(d,r8),rn
        elif kind < 0.78:
            p.op(rng.choice((0x8080, 0x8180, 0x8480, 0x8580)) | d)  # .b and .w with r0
        elif kind < 0.83:                                           # @r9+
            p.op(nm("mov", 9, 8), *(rng.choice((0x6096, 0x6095, 0x6094)) | rng.randrange(8) << 8
                                    for _ in range(1)))
        elif kind < 0.87:                                           # @-r9
            p.op(nm("mov", 9, 8), 0x7940, rng.choice((0x2906, 0x2905, 0x2904)) | n << 4)
        elif kind < 0.91:                                           # mac.l, mac.w @r9+,@r10+
            p.op(nm("mov", 9, 8), nm("mov", 10, 8), 0x7A10,
                 *[rng.choice((0x09AF, 0x49AF))] * rng.randrange(1, 4))
        elif kind < 0.93:
            p.op(0x481B)                                            # tas.b @r8
        elif kind < 0.97:                                           # bt, bf over some
            skip = rng.randrange(1, 4)
            p.op(rng.choice((0x8900, 0x8B00)) | skip - 1, *(random_alu(rng) for _ in range(skip)))
        else:                                                       # bt/s, bf/s, bra: delay slot
            skip = rng.randrange(1, 4)
            p.op(rng.choice((0x8D00, 0x8F00, 0xA000)) | skip,
                 *(random_alu(rng) for _ in range(skip + 1)))
    keep_results(p)


def turns_of(start, step, limit, compare, before, until):
    """How often a loop runs that adds step to a counter and compares it with limit; None: 800 or more."""
    def signed(x):
        return x - (1 << 32) if x >> 31 else x

    value = start
    for turn in range(1, 800):
        if before:
            value = value + step & 0xFFFFFFFF
        a, b = (value, limit) if compare in ("cmphs", "cmphi") else (signed(value), signed(limit))
        result = a >= b if compare in ("cmphs", "cmpge") else a > b
        if not before:
            value = value + step & 0xFFFFFFFF
        if result == until:
            return turn
    return None


def random_wait(p, rng, name):
    """A loop that waits for a register with a limit of turns: most of them run out of turns, some see the register change.
    r2 the counter, r3 the limit, r7 also counts. The results are kept as those of random_block."""
    while True:
        compare, until = rng.choice(("cmphs", "cmpge", "cmphi", "cmpgt")), rng.random() < 0.8
        step = rng.choice((1, 1, 1, 2, 3, 7, 100, -1, -1, -5))
        limit = rng.choice((0, 1, 300, 0x7FFFFFFF, 0x7FFFFFF0, 0x80000000, 0x80000005, 0xFFFFFFFF, 0xFFFFFFF0, rng.getrandbits(32)))
        start = limit - step * rng.randrange(1, 500) + rng.randrange(-3, 4) & 0xFFFFFFFF
        before = rng.random() < 0.5
        turns = turns_of(start, step, limit, compare, before, until)
        if turns and (turns > 30 or rng.random() < 0.1):
            break
    # the screen's status (bit 2: horizontal blank, it changes), its mode, the CD block's flags and data port
    address, bits = rng.choice(((0x25F80004, 4), (0x25F80004, 4), (0x25F80000, 1), (0x25890008, 0), (0x25890008, 2), (0x25898000, 0)))
    for r in range(8):
        p.op(0x50B0 | r << 8 | r)
    p.load(2, start)
    p.load(3, limit)
    p.load(5, address)
    p.op(0xE700)
    p.label(name)
    kind = rng.randrange(4)
    if kind:
        p.op(0x6051)  # mov.w @r5,r0
    if kind > 1:
        p.op(0xC800 | bits)  # tst #bits,r0
        p.branch(0x8900 if rng.random() < 0.9 else 0x8B00, name + " over")
        p.branch(0xA000, name + " out")
        p.op(nm("mov", 6, 0))
        p.label(name + " over")
    if rng.random() < 0.3:
        p.op(0x7701)
    add = 0x7200 | step & 0xFF
    test = nm(compare, 2, 3)
    if before:
        p.op(add, test)
        p.branch(0x8B00 if until else 0x8900, name)
    elif rng.random() < 0.5:
        p.op(test, add)
        p.branch(0x8B00 if until else 0x8900, name)
    else:
        p.op(test)
        p.branch(0x8F00 if until else 0x8D00, name)
        p.op(add)
    p.label(name + " out")
    keep_results(p)


CHANGES = 1500
SPARE = 0x0607FF00  # RAM that nothing reads


def random_change(rng, regs):
    """(wait in the picture, address, value, size): `regs` remembers the registers."""
    vram, color, vdp1, vdp2 = 0x25E00000, 0x25F00000, 0x25D00000, 0x25F80000
    wait = rng.choice((0, 0, rng.randrange(1, 60000)))
    kind = rng.random()

    def register(offset, value):
        regs[offset] = value
        return wait, vdp2 + offset, value, 2

    if kind < 0.40:
        return 0, SPARE, 0, 2
    if kind < 0.48:  # the same value again
        offset = rng.choice(sorted(regs))
        return wait, vdp2 + offset, regs[offset], 2
    if kind < 0.60:  # a point of the bitmap, or of the tables at the end of the VRAM
        return wait, vram + rng.choice((rng.randrange(0, 0x1C000, 4), rng.randrange(0x7C000, 0x7E100, 4))), rng.getrandbits(32) & 0x7FFF7FFF, 4
    if kind < 0.67:
        return wait, color + rng.randrange(0, 0x200, 2), rng.getrandbits(15), 2
    if kind < 0.72:  # size, interlace, display off (soon on again: see `random_changes`)
        return register(0x00, rng.choice((0x8000, 0x8000, 0x8001, 0x8010, 0x80C0, 0x0000)))
    if kind < 0.76:  # mode of the colors
        return register(0x0E, rng.choice((0x0000, 0x1000, 0x2000)))
    if kind < 0.90:
        return register(*rng.choice((
            (0x70, rng.randrange(0, 256)), (0x74, rng.randrange(0, 200)), (0x22, rng.choice((0, 0x3301, 0x7701))),
            (0x20, rng.choice((0x0001, 0x0000, 0x0101))), (0xF8, rng.randrange(0, 8)), (0xF0, rng.choice((0x0606, 0x0101))),
            (0x9A, rng.choice((0x0000, 0x0002, 0x0004, 0x0001))),  # line and cell scroll
            (0xA0, 0x0003), (0xA2, 0xE000), (0x9C, 0x0003), (0x9E, rng.choice((0xE000, 0xE400))),
            (0xC0, rng.randrange(0, 200)), (0xC2, rng.randrange(0, 100)), (0xC4, rng.randrange(200, 600)), (0xC6, rng.randrange(100, 224)),
            (0xD0, rng.choice((0x0000, 0x0002, 0x0003))), (0xD8, rng.choice((0x0000, 0x8003))), (0xDA, 0xE800),
            (0xEC, rng.choice((0x0000, 0x0001))), (0x108, rng.randrange(0, 32)), (0x110, rng.choice((0x0000, 0x0001, 0x0041))),
            (0x114, rng.randrange(0, 512)), (0x116, rng.randrange(0, 512)), (0xE2, rng.choice((0x0000, 0x0020))))))
    return 0, *rng.choice((
        (vdp1 + 2, 0x0003, 2), (vdp1 + 2, 0x0002, 2), (vdp1 + 2, rng.choice((0x0000, 0x0003)), 2),  # change the framebuffers now, by hand, at every field
        (vdp1 + 4, rng.choice((0x0001, 0x0002)), 2), (vdp1 + 0, rng.choice((0x0000, 0x0000, 0x0002)), 2),
        (0x25C0004C, rng.randrange(0, 300) << 16 | 40, 4), (0x25C00046, 0x8000 | rng.getrandbits(15), 2),
        (0x25C80000 + rng.randrange(0, 0x38000, 2), 0x8000 | rng.getrandbits(15), 2)))


def aimed_changes(rng, kind):
    vdp1, vdp2 = 0x25D00000, 0x25F80000
    if kind == "vdp1":
        out = [(0, vdp1 + 2, 0x0002, 2)]
        while len(out) < CHANGES:
            out += [(0, 0x25C0004C, rng.randrange(0, 280) << 16 | rng.randrange(0, 100), 4), (0, vdp1 + 2, 0x0003, 2)]
            out += [(0, SPARE, 0, 2)] * rng.randrange(1, 12)
        return out[:CHANGES]
    out = [(0, vdp1 + 2, 0x0002, 2), (0, vdp2 + 0x9C, 0x0003, 2), (0, vdp2 + 0x9E, 0xE000, 2), (0, vdp2 + 0x9A, 0x0001, 2)]
    out += [(0, 0x25E00000 + rng.randrange(0, 0x1C000, 4), rng.getrandbits(32), 4) for _ in range(300)]  # something to scroll
    while len(out) < CHANGES:
        out.append((rng.randrange(1, 60000), 0x25E7C000 + 4 * rng.randrange(0, 40), rng.randrange(0, 64) << 16, 4))
        out += [(0, SPARE, 0, 2)] * rng.randrange(1, 6)
    return out[:CHANGES]


def random_changes(rng, kind="all"):
    if kind != "all":
        return aimed_changes(rng, kind)
    regs, out = {0x00: 0x8000, 0x0E: 0, 0x20: 0x0001, 0x70: 0, 0x74: 0, 0xF0: 0x0606, 0xF8: 3}, []
    out.append((0, 0x25D00002, 0x0002, 2))
    while len(out) < CHANGES:
        change = random_change(rng, regs)
        out.append(change)
        if change[1] == 0x25F80000 and change[2] != 0x8000 or change[1] == 0x25D00002 and change[2] == 0:
            for _ in range(rng.randrange(1, 9)):  # some frames of it, and back
                out.append(random_change(rng, regs) if rng.random() < 0.5 else (0, SPARE, 0, 2))
            regs[0x00] = 0x8000
            out += [(0, 0x25F80000, 0x8000, 2), (0, 0x25D00002, 0x0002, 2)]
    return out[:CHANGES]


def change_frames(p):
    """Every frame takes the next change of the table."""
    nop = FIXED["nop"]
    p.label("frame")
    p.load(1, 0x25F80000)  # with the display off it always says vertical blank: wait about a frame
    p.op(0x6011, 0x4011)
    p.branch(0x8B00, "display on")
    p.load(2, 120000)
    p.label("off")
    p.op(0x4210)
    p.branch(0x8B00, "off")
    p.branch(0xA000, "next change")
    p.op(nop)
    p.label("display on")
    p.load(1, 0x25F80004)  # TVSTAT
    p.label("change out")
    p.op(0x6011, 0xC808)
    p.branch(0x8B00, "change out")
    p.label("change in")
    p.op(0x6011, 0xC808)
    p.branch(0x8900, "change in")
    p.label("next change")
    p.op(0x7E01)
    p.load(1, FRAMES)
    p.op(0x21E2)
    p.op(nm("mov", 0, 14), 0x7001)  # which change: the frame number, over and over
    p.load(2, CHANGES)
    p.label("wrap")
    p.op(nm("cmphs", 0, 2))
    p.branch(0x8B00, "wrapped")
    p.op(nm("sub", 0, 2))
    p.branch(0xA000, "wrap")
    p.op(nop)
    p.label("wrapped")
    p.op(0x4008, 0x4008)  # 16 bytes each
    p.load(1, "changes")
    p.op(nm("add", 1, 0), 0x6216, 0x6316, 0x6416, 0x6516)  # r2 wait, r3 address, r4 value, r5 size
    p.op(0x2228)
    p.branch(0x8900, "change")
    p.load(1, 0x25F80000)
    p.op(0x6011, 0x4011)
    p.branch(0x8900, "change")  # the display is off
    p.load(1, 0x25F80004)
    p.label("shown")
    p.op(0x6011, 0xC808)
    p.branch(0x8B00, "shown")
    p.label("lines")
    p.op(0x4210)
    p.branch(0x8B00, "lines")
    p.label("change")
    p.op(nm("mov", 0, 5), 0x8804)
    p.branch(0x8900, "long")
    p.op(0x2341)
    p.branch(0xA000, "frame")
    p.op(nop)
    p.label("long")
    p.op(0x2342)
    p.branch(0xA000, "frame")
    p.op(nop)
    p.flush()


def build_program(seed, blocks=40, loops=3, length=48, play=False, trace=False, changes=None, waits=False):
    rng = random.Random(seed)
    p = Program()
    nop = FIXED["nop"]

    def store(address, value, size=2):
        """Constant to a hardware register; uses r0 and r1."""
        p.load(1, address)
        p.load(0, value)
        p.op({1: 0x2100, 2: 0x2101, 4: 0x2102}[size])

    p.op(0xE0F0 & 0xFFFF, 0x400E)  # mov #-16,r0; ldc r0,sr: no interrupts
    p.load(15, 0x06020000)
    p.load(8, MASTER_DATA)
    p.load(11, MASTER_DATA + 0x1000)
    p.branch(0xB000, "fill")
    p.op(nop)
    store(MASTER_DATA + 0x1040, TRACE[MASTER_DATA], 4)
    store(SLAVE_DATA + 0x1040, TRACE[SLAVE_DATA], 4)
    # VDP2: one 512x256 bitmap of 256 colors below the sprites
    for reg, value in ((0x00, 0x8000), (0x0E, 0), (0x10, 0x4444), (0x12, 0x4444), (0x20, 0x0001),
                       (0x28, 0x0012), (0x2C, 0), (0x3C, 0), (0x70, 0), (0x74, 0), (0x78, 1),
                       (0x7A, 0), (0x7C, 1), (0x7E, 0), (0xAC, 0x0003), (0xAE, 0xF000),
                       (0xE0, 0x0020), (0xF0, 0x0606), (0xF8, 0x0003)):
        store(0x25F80000 + reg, value)
    p.branch(0xA000, "video")
    p.op(nop)
    p.flush()

    p.label("video")
    p.load(1, 0x25F00000)  # colors
    p.load(2, 0x0421)
    p.load(3, 256)
    p.op(0xE000)
    p.label("colors")
    p.op(0x2101, 0x7102, nm("add", 0, 2), 0x4310)
    p.branch(0x8B00, "colors")
    p.load(1, 0x25E00000)  # bitmap
    p.load(2, 0x01010101)
    p.load(3, 0x8000)
    p.op(0xE000)
    p.label("bitmap")
    p.op(0x2102, 0x7104, nm("add", 0, 2), 0x4310)
    p.branch(0x8B00, "bitmap")
    p.load(1, 0x25C10000)  # texture
    p.load(2, 0x8421)
    p.load(3, 32 * 32)
    p.op(nm("mov", 0, 2))
    p.label("texture")
    p.op(0x2101, 0x7102, nm("add", 0, 2), 0xCB80, 0x4310)
    p.branch(0x8B00, "texture")
    p.load(4, "commands")
    p.load(1, 0x25C00000)
    p.load(3, 6 * 16)
    p.label("copy")
    p.op(0x6045, 0x2101, 0x7102, 0x4310)
    p.branch(0x8B00, "copy")
    for reg, value in ((0, 0), (2, 0), (4, 2), (6, 0), (8, 0), (10, 0x50DF)):
        store(0x25D00000 + reg, value)
    p.branch(0xA000, "sound")
    p.op(nop)
    p.flush()

    p.label("sound")
    p.load(1, 0x25A00000)  # a saw of 128 samples
    p.load(2, 512)
    p.load(3, 128)
    p.load(0, 0xFFFF8000)
    p.label("wave")
    p.op(0x2101, 0x7102, nm("add", 0, 2), 0x4310)
    p.branch(0x8B00, "wave")
    store(0x25B00400, 0x020F)
    for reg, value in ((2, 0), (4, 0), (6, 128), (8, 0x001F), (10, 0x001F), (12, 0x0010), (14, 0),
                       (16, 0), (18, 0), (20, 0), (22, 0xE000), (0, 0x1820)):
        store(0x25B00000 + reg, value)
    store(SLAVE_ENTRY, "slave", 4)
    store(SHARED, 0, 4)
    store(SHARED + 4, 0, 4)
    store(0x20100063, 1, 1)
    store(0x2010001F, 2, 1)  # SSHON
    if play:
        # get the table of contents, connect the drive to no filter (the audio needs none),
        # then play track 2 for ever
        for name, command in (("toc", (0x0200, 0, 0, 0)), ("no filter", (0x3000, 0, 0xFF00, 0)),
                              ("play", (0x1000, 0x0201, 0x0F00, 0x0263))):
            store(0x25890008, 0)  # HIRQ
            for reg, value in zip((0x18, 0x1C, 0x20, 0x24), command):
                store(0x25890000 + reg, value)
            p.load(1, 0x25890008)
            p.label(name)
            p.op(0x6011, 0xC801)  # until CMOK
            p.branch(0x8900, name)
    p.op(0xEE00)  # r14: frame number
    p.branch(0xA000, "frame")
    p.op(nop)
    p.flush()

    if changes:
        change_frames(p)
    frame = "never" if changes else "frame"
    p.label(frame)
    p.load(1, 0x25F80004)  # TVSTAT
    p.label("out")
    p.op(0x6011, 0xC808)
    p.branch(0x8B00, "out")
    p.label("in")
    p.op(0x6011, 0xC808)
    p.branch(0x8900, "in")
    p.op(0x7E01)
    p.load(1, FRAMES)
    p.op(0x21E2)
    p.load(1, SHARED)  # the slave starts
    p.op(0x21E2)
    p.branch(0xB000, "blocks")
    p.op(nop)
    # code rewritten before each call: mov #frame,r0
    p.load(1, "patched")
    p.op(nm("mov", 0, 14), 0x8011, 0x410B, nop, 0x1B0A)
    # polygon and sprite: X from the frame number
    p.load(1, 0x25C0004C)
    p.op(nm("mov", 0, 14), 0xC97F, 0x2101, 0x7050, 0x8112, 0x7120, 0x8110, 0x7050, 0x8112)
    # back screen
    p.load(1, 0x25E7E000)
    p.op(0x21E1)
    # pitch: another every 32 frames
    p.op(nm("mov", 0, 14), 0x4009, 0x4009, 0x4001, 0xC90F, 0x4018, 0x4001, 0x4001)
    p.load(1, 0x25B00010)
    p.op(0x2101)
    p.load(1, SHARED + 4)
    p.label("join")
    p.op(0x6012, nm("cmpeq", 0, 14))
    p.branch(0x8B00, "join")
    p.branch(0xA000, frame)
    p.op(nop)
    p.flush()

    p.label("slave")
    p.load(15, 0x06022000)
    p.load(8, SLAVE_DATA)
    p.load(11, SLAVE_DATA + 0x1000)
    p.branch(0xB000, "fill")
    p.op(nop, 0xEE00)
    store(SLAVE_DATA + 0x1040, TRACE[SLAVE_DATA], 4)
    p.label("ask")
    p.load(1, SHARED)
    p.label("wait")
    p.op(0x6012, nm("cmpeq", 0, 14))
    p.branch(0x8900, "wait")
    p.op(nm("mov", 14, 0))
    p.branch(0xB000, "blocks")
    p.op(nop)
    p.load(1, SHARED + 4)
    p.op(0x21E2)
    p.branch(0xA000, "ask")
    p.op(nop)
    p.flush()

    p.label("patched")
    p.op(0xE000, 0x000B, nop, nop)

    p.label("fill")  # 8 kB of pseudo-random data from r8
    p.load(0, 0x12345678)
    p.op(nm("add", 0, 8))
    p.load(2, 1664525)
    p.load(3, 2048)
    p.op(nm("mov", 1, 8))
    p.label("filling")
    p.op(nm("mull", 0, 2), 0x001A, 0x7067, 0x2102, 0x7104, 0x4310)
    p.branch(0x8B00, "filling")
    p.op(0x000B, nop)
    p.flush()

    p.label("blocks")  # all the blocks, `loops` times
    p.op(0x4F22, 0xED00 | loops)
    p.label("again")
    p.load(0, "table")
    p.op(0x2F06)
    p.label("next")
    p.op(0x61F2, 0x6016, 0x2F12, 0x2008)  # r1 = @sp; r0 = @r1+; @sp = r1; tst r0,r0
    p.branch(0x8900, "end")
    p.op(0x400B, nop)
    if trace:
        p.op(nm("mov", 0, 11), 0x7040, 0x6102)  # r0 = r11 + 64; r1 = @r0
        p.op(0x0302, 0x1130 | 10)  # stc sr,r3
        for i in range(10):
            p.op(0x52B0 | i, 0x1120 | i)
        p.op(0xE200)
        for i in range(16):  # the data the blocks use, folded
            p.op(0x5380 | i, 0x4204, nm("add", 2, 3))
        p.op(0x1120 | 11)
        p.op(0x7100 | 4 * TRACE_WORDS, 0x2012)
    p.branch(0xA000, "next")
    p.op(nop)
    p.label("end")
    p.op(0x7F04, 0x4D10)
    p.branch(0x8B00, "again")
    p.op(0x4F26, 0x000B, nop)
    p.flush()
    p.label("table")
    p.table([f"block{i}" for i in range(blocks)] + [0])
    for i in range(blocks):
        p.label(f"block{i}")
        if waits and i % 2:
            random_wait(p, rng, f"wait{i}")
        else:
            random_block(p, rng, length)

    p.label("commands")
    clip = [0x0009, 0, 0, 0, 0, 0, 0, 0, 0, 0, 319, 223, 0, 0, 0, 0]
    local = [0x000A] + [0] * 15
    polygon = [0x0004, 0, 0x00C0, 0x83FF, 0, 0, 0, 40, 80, 40, 60, 100, 10, 90, 0, 0]
    sprite = [0x0002, 0, 0x00E8, 0, 0x2000, 0x0420, 100, 120, 180, 120, 160, 200, 110, 190, 0, 0]
    mesh = [0x0004, 0, 0x01C0, 0xFC1F, 0, 0, 200, 50, 300, 60, 290, 150, 210, 140, 0, 0]
    p.op(*clip, *local, *polygon, *sprite, *mesh, 0x8000, *[0] * 15)
    if changes:
        p.flush()  # even
        p.label("changes")
        p.table([value for change in random_changes(rng, changes) for value in change])
    return p


def both(value):
    return struct.pack("<I", value) + struct.pack(">I", value)


def record(name, sector, size, folder=False):
    body = (b"\0" + both(sector) + both(size) + bytes(7) + bytes([2 if folder else 0, 0, 0])
            + b"\1\0\0\1" + bytes([len(name)]) + name)
    body += b"\0" * ((len(body) + 1) % 2)
    return bytes([len(body) + 1]) + body


def build_disc(program, area="JTUBKAEL"):
    def sector(data):
        return data.ljust(2048, b"\0")

    head = bytearray(2048)
    head[0:16] = b"SEGA SEGASATURN "
    head[0x10:0x20] = b"LUME TEST DISC  "
    head[0x20:0x40] = b"LUME-0001 V1.00020000101CD-1/1  "
    head[0x40:0x50] = area.encode("ascii").ljust(16)
    head[0x50:0x60] = b"J               "
    head[0x60:0xD0] = b"TEST".ljust(0x70)
    head += bytes(2048)
    struct.pack_into(">I", head, 0xE0, 4096)
    struct.pack_into(">II", head, 0xE8, 0x06020000, 0x06022000)
    struct.pack_into(">I", head, 0xF0, LOAD)
    # the console starts here, at 0x06002E00: mov.l =LOAD,r0; jmp @r0; nop
    struct.pack_into(">HHHHI", head, 0xE00, 0xD001, 0x402B, 0x0009, 0x0009, LOAD)
    volume = bytearray(2048)
    volume[0:7] = b"\1CD001\1"
    root = record(b"\0", 20, 2048, folder=True)
    volume[156:156 + len(root)] = root
    folder = root + record(b"\1", 20, 2048, folder=True) + record(b"TEST.BIN;1", 21, len(program))
    sectors = [bytes(head)] + [sector(b"")] * 14 + [bytes(volume), sector(b"\xffCD001\1")]
    sectors += [sector(b"")] * 2 + [sector(folder)]
    data = b"".join(sectors) + program
    return data.ljust(max(len(data) + 2047 & ~2047, 400 * 2048), b"\0")


def raw_sectors(data):
    """2048-byte sectors as the 2352 bytes of a data track (no error correction codes)."""
    out = []
    for i in range(len(data) // 2048):
        m, s, f = (i + 150) // 4500, (i + 150) // 75 % 60, (i + 150) % 75
        address = bytes(v // 10 << 4 | v % 10 for v in (m, s, f))
        out.append(b"\0" + b"\xff" * 10 + b"\0" + address + b"\1" + data[i * 2048:i * 2048 + 2048]
                   + bytes(288))
    return b"".join(out)


def tone(seconds):
    samples = (int(12000 * math.sin(i * 2 * math.pi * 441 / 44100)) for i in range(44100 * seconds))
    return b"".join(struct.pack("<hh", s, -s) for s in samples)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("file")
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--audio", action="store_true")
    parser.add_argument("--trace", action="store_true")
    parser.add_argument("--blocks", type=int, default=40, help="blocks of random code")
    parser.add_argument("--loops", type=int, default=3, help="times a frame runs them")
    parser.add_argument("--length", type=int, default=48, help="of a block")
    parser.add_argument("--changes", nargs="?", const="all", choices=("all", "vdp1", "cells"), help="the test of the pictures left out")
    parser.add_argument("--waits", action="store_true", help="loops with a limit of turns between the blocks")
    parser.add_argument("--area", default="JTUBKAEL", help="codes of the areas; E is 50 Hz")
    args = parser.parse_args()
    data = build_disc(build_program(args.seed, args.blocks, args.loops, args.length, args.audio,
                                    args.trace, args.changes, args.waits).bytes(), args.area)
    if not args.audio:
        with open(args.file, "wb") as f:
            f.write(data)
        return
    name = args.file.rsplit(".", 1)[0]
    track = len(data) // 2048
    with open(name + ".bin", "wb") as f:
        f.write(raw_sectors(data) + tone(20))
    with open(name + ".cue", "w", encoding="ascii") as f:
        f.write(f'FILE "{name.rsplit("/", 1)[-1]}.bin" BINARY\n  TRACK 01 MODE1/2352\n'
                f"    INDEX 01 00:00:00\n  TRACK 02 AUDIO\n"
                f"    INDEX 01 {track // 4500:02d}:{track // 75 % 60:02d}:{track % 75:02d}\n")


if __name__ == "__main__":
    main()
