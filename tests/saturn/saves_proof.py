"""The save routines of Yaba Sanshiro before (a) and after (b) patch 0014, driven as a game does, on images made here.

    python tests/saturn/saves_proof.py <folder>

The folder has a/ and b/, each with yabause/src/bios.c: the tree with the patches up to 0013, and with 0014 too.

After every operation an independent reader checks each save (list, data, no block in two saves) and that nobody else's bytes changed."""
import ctypes
import multiprocessing
import random
import subprocess
import sys
from pathlib import Path

if len(sys.argv) != 2:
    sys.exit(__doc__)
HERE = Path(sys.argv[1])
BLOCK, SIG = 64, b"BackUpRam Format"
BUP = 0x06300000

STUB = """
#include <stdlib.h>
#include <string.h>
#include <stdio.h>
typedef unsigned char u8; typedef signed char s8; typedef unsigned short u16; typedef unsigned int u32; typedef int s32;
#define UNUSED
#define FASTCALL
#define LOG(...)
typedef struct { struct { u32 R[16], PC, PR; } regs; } SH2_struct;
static void SH2GetRegisters(SH2_struct *s, void *r) {} static void SH2SetRegisters(SH2_struct *s, void *r) {}
typedef struct { char filename[12]; char comment[11]; u8 language; u8 year, month, day, hour, minute, week; u32 date; u32 datasize; u16 blocksize; } saveinfo_struct;
static u8 *mem, work[0x200000]; static u32 filesize, stats, wild;
static u8 MappedMemoryReadByte(u32 a, void *c) { if (a < sizeof work) return work[a]; a -= 0x06300000; return a < filesize ? mem[a] : 0; }
static void MappedMemoryWriteByte(u32 a, u8 v, void *c) { if (a < sizeof work) { work[a] = v; return; } a -= 0x06300000; if (a < filesize) mem[a | 1] = v; else wild++; }
static void MappedMemoryWriteWord(u32 a, u16 v, void *c) { MappedMemoryWriteByte(a, v >> 8, c); MappedMemoryWriteByte(a + 1, v, c); }
static u32 MappedMemoryReadLongNocache(u32 a) { return work[a] << 24 | work[a + 1] << 16 | work[a + 2] << 8 | work[a + 3]; }
static void MappedMemoryWriteLongNocache(u32 a, u32 v) { work[a] = v >> 24; work[a + 1] = v >> 16; work[a + 2] = v >> 8; work[a + 3] = v; }
static u32 GetDeviceStats(u32 d, u32 *size, u32 *addr, u32 *bs) { *addr = 0x06300000; *size = stats; *bs = 0x40; return 0; }
static int CheckHeader(u32 d) { return 0; }
static void YabFlushBackups(void) {}
static void (*Bios_onBackupWrite)(char *, char *, int);
"""
TAIL = """
void set_mem(u8 *m, u32 n, u32 s) { mem = m; filesize = n; stats = s; wild = 0; }
u8 *ram(void) { return work; }
u32 wild_writes(void) { return wild; }
static u32 call(void (*f)(SH2_struct *), u32 a, u32 b, u32 c, u32 d) { SH2_struct s; memset(&s, 0, sizeof s); s.regs.R[4] = a; s.regs.R[5] = b; s.regs.R[6] = c; s.regs.R[7] = d; f(&s); return s.regs.R[0]; }
u32 b_write(u32 info, u32 data, u32 keep) { return call(BiosBUPWrite, 0, info, data, keep); }
u32 b_read(u32 name, u32 data) { return call(BiosBUPRead, 0, name, data, 0); }
u32 b_delete(u32 name) { return call(BiosBUPDelete, 0, name, 0, 0); }
u32 b_verify(u32 name, u32 data) { return call(BiosBUPVerify, 0, name, data, 0); }
u32 b_dir(u32 name, u32 most, u32 to) { return call(BiosBUPDirectory, 0, name, most, to); }
u32 b_status(u32 want, u32 to) { return call(BiosBUPStatus, 0, want, to, 0); }
"""


def build(side):
    text = (HERE / side / "yabause/src/bios.c").read_bytes().decode("latin-1").replace("\r\n", "\n")

    def cut(sig):
        a = text.index(sig)
        return text[a:text.index("\n}", a) + 2]
    first = text.index("static int CalcSaveSize(" if side == "a" else "/* A block number has 16 bits")
    helpers = text[first:text.index("static void FASTCALL BiosBUPInit(") if "static void FASTCALL BiosBUPInit(" in text else text.index("void FASTCALL BiosBUPInit(")]
    funcs = [cut(f"FASTCALL BiosBUP{n}(SH2_struct * sh)\n{{").join(["static void ", ""]) for n in ("Status", "Write", "Read", "Delete", "Directory", "Verify")]
    (HERE / f"{side}.c").write_text(STUB + helpers + "\n".join(funcs) + TAIL)
    extra = ["-fsanitize=undefined", "-fno-sanitize=shift", "-fsanitize-trap=all"] if side == "b" else []
    subprocess.run(["gcc", "-w", "-O1", "-g", "-shared", "-fPIC", *extra, "-o", HERE / f"{side}.so", HERE / f"{side}.c"], check=True)
    lib = ctypes.CDLL(str((HERE / f"{side}.so").resolve()))
    lib.ram.restype = ctypes.c_void_p
    return lib


class Memory:
    def __init__(self, lib, filesize, stats, image=None):
        self.lib, self.stats = lib, stats
        if image is None:
            image = bytearray(b"\xff\x00" * (filesize // 2))
            image[1:128:2] = SIG * 4
        self.buf = ctypes.create_string_buffer(bytes(image), len(image))
        self.ram = lib.ram()

    def on(self):
        self.lib.set_mem(self.buf, len(self.buf), self.stats)
        return self.lib

    def odd(self):
        return self.buf.raw[1::2]

    def poke(self, at, data):
        ctypes.memmove(self.ram + at, data, len(data))

    def write(self, name, data, keep=0):
        self.poke(0x1000, name.encode().ljust(12, b"\0") + b"made here\0" + b"\0\0" + (77).to_bytes(4, "big") + len(data).to_bytes(4, "big"))
        assert len(name) <= 11
        self.poke(0x10000, data)
        return self.on().b_write(0x1000, 0x10000, keep)

    def read(self, name, size):
        self.poke(0x2000, name.encode().ljust(12, b"\0"))
        self.poke(0x10000, b"\xaa" * (size + 8))
        r = self.on().b_read(0x2000, 0x10000)
        return r, ctypes.string_at(self.ram + 0x10000, size)

    def delete(self, name):
        self.poke(0x2000, name.encode().ljust(12, b"\0"))
        return self.on().b_delete(0x2000)

    def verify(self, name, data):
        self.poke(0x2000, name.encode().ljust(12, b"\0"))
        self.poke(0x10000, data)
        return self.on().b_verify(0x2000, 0x10000)

    def free(self):
        self.on().b_status(0, 0x3000)
        return int.from_bytes(ctypes.string_at(self.ram + 0x3010, 4), "big")

    def names(self):
        self.poke(0x2000, bytes(12))
        n = self.on().b_dir(0x2000, 256, 0x100000)
        raw = ctypes.string_at(self.ram + 0x100000, 36 * n)
        return {raw[36 * i:36 * i + 11].rstrip(b"\0").decode(): (int.from_bytes(raw[36 * i + 28:36 * i + 32], "big"),
                                                               int.from_bytes(raw[36 * i + 32:36 * i + 34], "big")) for i in range(n)}


def saves(odd):
    """The independent reader: {name: (blocks, data)}; ValueError when a save is broken or shares a block."""
    out, seen = {}, set()
    for at in range(2, len(odd) // BLOCK):
        if not odd[at * BLOCK] & 0x80:
            continue
        head = odd[at * BLOCK:(at + 1) * BLOCK]
        blocks, body, k = [at], bytearray(head[34:]), 0
        while True:
            while len(body) < k + 2:
                if len(blocks) <= (len(body) - 30) // 60 + 1:
                    raise ValueError("list past the blocks")
                b = blocks[(len(body) - 30) // 60 + 1]
                body += odd[b * BLOCK + 4:(b + 1) * BLOCK]
            n = body[k] << 8 | body[k + 1]
            k += 2
            if n == 0:
                break
            if not 2 <= n < len(odd) // BLOCK or n in blocks:
                raise ValueError("bad block number")
            blocks.append(n)
        for b in blocks[(len(body) - 30) // 60 + 1:]:
            body += odd[b * BLOCK + 4:(b + 1) * BLOCK]
        size = int.from_bytes(head[30:34], "big")
        if len(body) < k + size:
            raise ValueError("data past the blocks")
        if seen & set(blocks):
            raise ValueError("a block in two saves")
        seen |= set(blocks)
        out[head[4:15].rstrip(b"\0").decode("latin-1")] = (blocks, bytes(body[k:k + size]))
    return out


def damage(m, want):
    """None, or what is wrong with the memory."""
    try:
        now = saves(m.odd())
    except ValueError as e:
        return str(e)
    if {k: v[1] for k, v in now.items()} != want:
        return "a save changed or is missing"
    return None


SIZES = [1, 26, 27, 28, 29, 30, 58, 86, 87, 88, 145, 500, 868, 869, 870, 871, 900, 1801, 3600, 6000]


def life(side, lib, filesize, stats, seed, steps, big):
    """One memory in use for a long time. Returns (operations, refused, what went wrong)."""
    rnd = random.Random(seed)
    m, want, refused = Memory(lib, filesize, stats), {}, 0
    for step in range(steps):
        kind = rnd.random()
        if kind < 0.22 and want:
            name = rnd.choice(sorted(want))
            if m.delete(name) != 0:
                return step, refused, "delete failed"
            del want[name]
        else:
            name = rnd.choice(sorted(want)) if kind < 0.5 and want else f"S_{rnd.randrange(90):03}"
            data = rnd.randbytes(rnd.choice(SIZES) if rnd.random() < .5 else rnd.randint(1, big))
            r = m.write(name, data)
            if r == 0:
                want[name] = data
            elif r == 4:
                refused += 1
                n = (len(data) + 29) // 58 + 1
                used = sum((len(d) + 29) // 58 + 1 for k, d in want.items() if k != name)
                if side == "b" and n <= min(stats, filesize // 2) // BLOCK - 2 - used:
                    return step, refused, "refused with room"
            else:
                return step, refused, f"write error {r}"
        bad = damage(m, want)
        if bad:
            return step, refused, bad
        if side == "b" and step % 5 == 0:
            for name, data in want.items():
                if m.read(name, len(data)) != (0, data) or m.verify(name, data) != 0:
                    return step, refused, "the emulator reads it differently"
            assert m.names() == {k: (len(d), (len(d) + 29) // 58 + 1) for k, d in want.items()}
            assert m.free() == filesize // 128 - 2 - sum((len(d) + 29) // 58 + 1 for d in want.values()), (m.free(), step)
            assert m.lib.wild_writes() == 0
    return steps, refused, None


def old_memory(lib, seed):
    """A memory written by the code of before, or nothing when that code damaged it."""
    rnd = random.Random(1000 + seed)
    m, want = Memory(lib, 0x10000, 0x8000), {}
    for k in range(rnd.randint(1, 14)):
        data = rnd.randbytes(rnd.randint(1, 4000))
        if m.write(f"S_{k:02}", data) == 0:
            want[f"S_{k:02}"] = data
        if want and rnd.random() < .3:
            name = rnd.choice(sorted(want))
            m.delete(name)
            del want[name]
    return (None, None) if damage(m, want) else (m.buf.raw, want)


def apart(what, *args):
    """life() in its own process: the code of before may crash."""
    ctx = multiprocessing.get_context("fork")
    ours, theirs = ctx.Pipe(False)
    p = ctx.Process(target=lambda: theirs.send(what(*args)))
    p.start()
    theirs.close()
    try:
        out = ours.recv()
    except EOFError:
        out = (0, 0, "the emulator would crash")
    p.join()
    return out


def main():
    libs = {s: build(s) for s in "ab"}
    for label, filesize, stats, lives, steps, big in (("64 KiB", 0x10000, 0x8000, 60, 250, 6000), ("8 MiB", 0x800000, 0x800000, 6, 60, 60000)):
        for side in "ab":
            got = [apart(life, side, libs[side], filesize, stats, seed, steps, big) for seed in range(lives)]
            broken = [g for g in got if g[2]]
            print(f"{label} {'before' if side == 'a' else 'after '}: {len(broken)} of {lives} memories damaged, {sum(g[0] for g in got)} operations, "
                  f"{sum(g[1] for g in got)} refused for lack of room; {sorted({g[2] for g in broken})}, first at step {min((g[0] for g in broken), default='-')}")
            assert side == "a" or not broken
    # an old save survives a new one that does not fit
    for side in "ab":
        m = Memory(libs[side], 0x10000, 0x8000)
        assert m.write("OLD", b"o" * 1000) == 0 and m.write("FILL", b"f" * 27000) == 0
        r = m.write("OLD", b"n" * 9000)
        print("save that does not fit,", "before" if side == "a" else "after ", ": error", r, "- the old one", "stays" if "OLD" in saves(m.odd()) else "is LOST")
        # and one that fits only in the place of the old one is written
        if side == "b":
            assert m.write("OLD", b"n" * 1500) == 0 and saves(m.odd())["OLD"][1] == b"n" * 1500
            assert m.write("OLD", b"x", 1) == 6 and saves(m.odd())["OLD"][1] == b"n" * 1500
    # memories made by the code of before, not damaged: read by the new one, not a byte changed
    made = 0
    for seed in range(300):
        image, want = apart(old_memory, libs["a"], seed)[:2]
        if not want:
            continue
        made += 1
        n = Memory(libs["b"], 0x10000, 0x8000, image)
        assert all(n.read(k, len(d)) == (0, d) and n.verify(k, d) == 0 for k, d in want.items()) and n.buf.raw == image
    print(f"memories of before read by the new code: {made} sound ones of 300, all equal, no byte changed")
    # broken memories: the new code must end, and not crash
    rnd = random.Random(5)
    for turn in range(300):
        m = Memory(libs["b"], 0x10000, 0x8000)
        for k in range(8):
            m.write(f"S_{k:02}", rnd.randbytes(rnd.randint(1, 3000)))
        raw = bytearray(m.buf.raw)
        for _ in range(rnd.choice([1, 5, 200])):
            raw[rnd.randrange(128, len(raw)) | 1] = rnd.randrange(256)
        n = Memory(libs["b"], 0x10000, 0x8000, raw)
        n.free()
        n.write("NEW", b"z" * rnd.randint(1, 3000))
        n.delete("S_01")
    print("PASS broken memories: 300, always ended")


if __name__ == "__main__":
    main()
