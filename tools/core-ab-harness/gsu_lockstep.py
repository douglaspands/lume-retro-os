#!/usr/bin/env python3
"""Proves the threaded Super FX interpreter (fxthread.c, a Lume patch of snes9x2005) against the one
of upstream (fxinst.c), instruction by instruction (emulator-code-tuning 2.2).

    .venv/bin/python tools/core-ab-harness/gsu_lockstep.py <patched source of the core> <new folder>
    make -C <new folder> -f Makefile USE_BLARGG_APU=1
    gcc -O2 -o gsu_fuzz <new folder>/gsu_fuzz.c -ldl
    ./gsu_fuzz <new folder>/snes9x2005_plus_libretro.so 200000      # random programs
    ./framelog <new folder>/snes9x2005_plus_libretro.so <game> 6000 -I <buttons>     # a game

The new folder is a copy of the source where every run of the chip is made twice from the same
state. Before each instruction the registers, the flags, the pipe and the prefixes of the second run
are compared with the first; the memory of the chip and its registers at the end. The first
difference prints the last instructions of both and aborts; `LOCKSTEP equal` at the end is the
proof. The random programs run every one of the 1024 entries of the instruction table, also the ones
no game uses. To run after each upgrade of the core.
"""
import shutil
import sys
from pathlib import Path

src, dst = Path(sys.argv[1]), Path(sys.argv[2])
shutil.copytree(src, dst, ignore=shutil.ignore_patterns(".git", "*.o", "*.so"))


def edit(p, a, b):
    s = (dst / p).read_text()
    assert s.count(a) == 1, (p, a, s.count(a))
    (dst / p).write_text(s.replace(a, b))


edit("source/fxinst.h", """    uint32_t vOpcode = (uint32_t) PIPE; \\
""", """    uint32_t vOpcode = (uint32_t) PIPE; \\
    fx_trace(vOpcode, R15, GSU.vSign, GSU.vZero, GSU.vCarry, GSU.vOverflow, GSU.vRomBuffer, \\
             (int) (GSU.pvSreg - GSU.avReg), (int) (GSU.pvDreg - GSU.avReg), GSU.vStatusReg); \\
""")
edit("source/fxinst.h", "uint32_t fx_run(uint32_t nInstructions);", """uint32_t fx_run(uint32_t nInstructions);
void fx_trace(uint32_t op, uint32_t pc, uint32_t s, uint32_t z, uint32_t c, int32_t v, uint32_t rb, int sr, int dr,
              uint32_t sfr);""")
edit("source/fxinst.c", "return fx_run_threaded();", "return fx_lockstep();")
edit("source/fxthread.h", "uint32_t fx_run_threaded(void);", "uint32_t fx_run_threaded(void);\nuint32_t fx_lockstep(void);")
edit("source/fxthread.c", """      op = pipe; \\
      pipe = *p++; \\
""", """      op = pipe; \\
      fx_trace(op, (uint32_t) (p - prg), sign, zero, carry, overflow, rombuf, (int) (src - r), (int) (dst - r), \\
               ((uint32_t) ((tab - tables[0]) >> 8) & 3) << 8 | \\
               (((tab - tables[0]) >> 8) & 4 ? FLG_B : 0)); \\
      pipe = *p++; \\
""")
s = (dst / "source/fxthread.c").read_text()
# the tables passed by name do not go through `tab` in NEXT_IN: use the argument for the trace
s = s.replace("((uint32_t) ((tab - tables[0]) >> 8) & 3)", "((uint32_t) (((table) - tables[0]) >> 8) & 3)")
s = s.replace("(((tab - tables[0]) >> 8) & 4 ? FLG_B : 0)); \\", "((((table) - tables[0]) >> 8) & 4 ? FLG_B : 0)); \\")
s += r"""
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef struct { uint16_t r[15], pc; uint8_t op, fl, rb, sr, dr, st, col, por; } tr_t;
#define TRN (1u << 23)
static tr_t* tr;
static uint32_t trn, tri;
static int mode;
static unsigned long long total, runs;

static void show(const char* w, uint32_t i, const tr_t* t)
{
   int k;
   fprintf(stderr, "%s %u pc %04x op %02x st %02x flags(vczs) %x rb %02x s %d d %d col %02x por %02x:", w, i, t->pc,
           t->op, t->st, t->fl, t->rb, t->sr, t->dr, t->col, t->por);
   for (k = 0; k < 15; k++)
      fprintf(stderr, " %04x", t->r[k]);
   fprintf(stderr, "\n");
}

void fx_trace(uint32_t op, uint32_t pc, uint32_t s, uint32_t z, uint32_t c, int32_t v, uint32_t rb, int sr, int dr,
              uint32_t sfr)
{
   tr_t t;
   int k;
   if (!mode)
      return;
   memset(&t, 0, sizeof(t));
   for (k = 0; k < 15; k++)
      t.r[k] = (uint16_t) GSU.avReg[k];
   t.pc = (uint16_t) pc;
   t.op = (uint8_t) op;
   t.fl = (uint8_t) (!!(s & 0x8000) | (!(z & 0xffff)) << 1 | (c & 1) << 2 | (v >= 0x8000 || v < -0x8000) << 3);
   t.rb = (uint8_t) rb;
   t.sr = (uint8_t) sr;
   t.dr = (uint8_t) dr;
   t.st = (uint8_t) (((sfr >> 8) & 3) | (sfr & FLG_B ? 4 : 0));
   t.col = (uint8_t) GSU.vColorReg;
   t.por = (uint8_t) GSU.vPlotOptionReg;
   if (mode == 1)
   {
      if (trn < TRN)
         tr[trn] = t;
      trn++;
   }
   else
   {
      if (tri < TRN && (tri >= trn || memcmp(&tr[tri], &t, sizeof(t))))
      {
         uint32_t j = tri > 6 ? tri - 6 : 0;
         fprintf(stderr, "LOCKSTEP differs, run %llu, instruction %u of %u\n", runs, tri, trn);
         for (; j <= tri && j < trn; j++)
            show("ref", j, &tr[j]);
         show("new", tri, &t);
         abort();
      }
      tri++;
   }
}

static void done(void)
{
   fprintf(stderr, "LOCKSTEP equal: %llu runs, %llu instructions\n", runs, total);
}

uint32_t fx_lockstep(void)
{
   static uint8_t *ram0, *ram1;
   static FxRegs_s g0, g1;
   uint32_t n = GSU.nRamBanks * 0x10000;
   if (!tr)
   {
      tr = malloc(TRN * sizeof(tr_t));
      ram0 = malloc(0x40000);
      ram1 = malloc(0x40000);
      atexit(done);
   }
   g0 = GSU;
   memcpy(ram0, GSU.pvRam, n);
   mode = 1;
   trn = tri = 0;
   fx_run(~0u - 1);
   g1 = GSU;
   memcpy(ram1, GSU.pvRam, n);
   GSU = g0;
   memcpy(GSU.pvRam, ram0, n);
   mode = 2;
   fx_run_threaded();
   mode = 0;
   runs++;
   total += trn;
   if (tri != trn || memcmp(ram1, GSU.pvRam, n))
   {
      fprintf(stderr, "LOCKSTEP differs at the end of run %llu: %u %u instructions, ram %d\n", runs, trn, tri,
              memcmp(ram1, GSU.pvRam, n));
      abort();
   }
#define SAME16(f) if ((uint16_t) g1.f != (uint16_t) GSU.f) { \
      fprintf(stderr, "LOCKSTEP " #f " %x %x\n", (unsigned) g1.f, (unsigned) GSU.f); abort(); }
   {
      int k;
      for (k = 0; k < 16; k++)
         SAME16(avReg[k]);
   }
   SAME16(vColorReg); SAME16(vPlotOptionReg); SAME16(vStatusReg); SAME16(vPrgBankReg); SAME16(vRomBankReg);
   SAME16(vRamBankReg); SAME16(vCacheBaseReg); SAME16(vLastRamAdr); SAME16(vPipe); SAME16(vRomBuffer);
   SAME16(vCarry);
   return ~0u;
}
"""


def rep(a, b):
    global s
    assert s.count(a) == 1, (s.count(a), a)
    s = s.replace(a, b)


# the random programs: endless loops are common in them, so each run has a limit of instructions
rep("static int mode;\n", "static int mode;\nstatic uint32_t limit;\nstatic jmp_buf out;\nstatic unsigned long seen[1024];\n")
rep("#include <stdio.h>\n", "#include <setjmp.h>\n#include <stdio.h>\n")
rep("   if (mode == 1)\n   {\n", "   if (mode == 1)\n   {\n      seen[(t.st & 3) << 8 | t.op]++;\n")
rep("   else\n   {\n      if (tri < TRN", "   else\n   {\n      if (limit && tri == trn)\n         longjmp(out, 1);\n      if (tri < TRN")
rep("   fx_run(~0u - 1);\n", "   fx_run(limit ? limit : ~0u - 1);\n")
rep("   fx_run_threaded();\n   mode = 0;\n", "   if (!setjmp(out))\n      fx_run_threaded();\n   else\n      cut = 1;\n   mode = 0;\n")
rep("   uint32_t n = GSU.nRamBanks * 0x10000;\n", "   uint32_t n = GSU.nRamBanks * 0x10000;\n   volatile int cut = 0;\n")
rep("   {\n      int k;\n      for (k = 0; k < 16; k++)\n", "   if (cut)\n      return ~0u;\n   {\n      int k;\n      for (k = 0; k < 16; k++)\n")
s += r"""
static uint64_t rs = 88172645463325252ull;
static uint32_t rnd(void)
{
   rs ^= rs << 13; rs ^= rs >> 7; rs ^= rs << 17;
   return (uint32_t) (rs >> 16);
}

__attribute__((visibility("default"))) void retro_fx_fuzz(int programs);
void retro_fx_fuzz(int programs)
{
   static uint8_t regs[0x300];
   uint8_t* rom = malloc(0x800000);
   uint8_t* ram = malloc(0x20000);
   FxInit_s in = { regs, 2, ram, 64, rom };
   int i, k, un = 0;
   for (k = 0; k < 0x800000; k++)
      rom[k] = (uint8_t) rnd();
   for (k = 0; k < 0x20000; k++)
      ram[k] = (uint8_t) rnd();
   FxReset(&in);
   GSU.pvRam = ram;
   limit = 3000;
   for (i = 0; i < programs; i++)
   {
      uint32_t bank = rnd() & 0x5f;
      if ((i & 7) == 0)
         bank = 0x70 + (rnd() & 1);
      for (k = 0; k < 32; k++)
         regs[k] = (uint8_t) rnd();
      regs[GSU_SFR] = (uint8_t) (FLG_G | (rnd() & 0x1e));
      regs[GSU_SFR + 1] = 0;
      regs[GSU_PBR] = (uint8_t) bank;
      regs[GSU_ROMBR] = (uint8_t) (rnd() & 0x7f);
      regs[GSU_RAMBR] = (uint8_t) (rnd() & 1);
      regs[GSU_CFGR] = (uint8_t) rnd();
      regs[GSU_SCBR] = (uint8_t) (rnd() & 0x3f);
      regs[GSU_SCMR] = (uint8_t) (0x18 | (rnd() & 0x27));
      fx_dirtySCBR();
      GSU.vPipe = (uint8_t) rnd();
      if (!GSU.vPipe)
         GSU.vPipe = 1;
      GSU.pvSreg = &GSU.avReg[(i & 1) ? rnd() & 15 : 0];
      GSU.pvDreg = &GSU.avReg[(i & 1) ? rnd() & 15 : 0];
      GSU.vPlotOptionReg = rnd() & 0x1f;
      GSU.vColorReg = rnd() & 0xff;
      FxEmulate(~0u);
   }
   for (k = 0; k < 1024; k++)
      un += !seen[k];
   fprintf(stderr, "fuzz: %d programs, %llu instructions, %d of 1024 opcodes never run\n", programs, total, un);
}
"""
(dst / "source/fxthread.c").write_text(s)
(dst / "gsu_fuzz.c").write_text("""#include <dlfcn.h>
#include <stdio.h>
#include <stdlib.h>
int main(int c, char** v)
{
   void* h = dlopen(v[1], RTLD_NOW);
   void (*f)(int) = h ? (void (*)(int)) dlsym(h, "retro_fx_fuzz") : 0;
   if (!f) { puts(dlerror()); return 1; }
   f(atoi(v[2]));
   return 0;
}
""")
