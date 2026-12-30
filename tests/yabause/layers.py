"""saturn-emulator 5.2: the VDP2's scroll layers drawn by cells against the drawing point by point.

    layers.py SRC OUT.c    SRC: the tree of the package with its patches applied

Takes vidsoft.c as it is and makes a program that draws the four scroll layers with random registers, both ways, and
compares every point of the layer: color, priority, line screen and shadow. The registers mix whole and fractional zoom,
line scroll, line zoom, vertical cell scroll, mosaic, the windows, the special priority and color calculation, bitmaps and
cells, every number of colors, the interlace and registers that change from line to line:

    gcc -O2 -w -I SRC/yabause/src -o layers OUT.c SRC/yabause/src/titan/titan.c SRC/yabause/src/vidshared.c \\
        -Wl,--unresolved-symbols=ignore-all -no-pie -lm && ./layers [COUNT] [SEED]
"""
import sys
from pathlib import Path

src = (Path(sys.argv[1]) / "yabause/src").resolve()
s = (src / "vidsoft.c").read_bytes().decode("latin-1").replace("\r\n", "\n")


def swap(old, new):
    global s
    assert s.count(old) == 1, (s.count(old), old)
    s = s.replace(old, new)


HEAD = "static int slow;\n#define ZOOMED %d\nstatic unsigned long by_cells, by_cells_zoom, by_points, by_points_not_asked;\n"
swap("      if (info->coordincx == 1.0f && info->mosaicxmask == 1 && !bad_cycle)\n      {\n",
     "      if (!slow && info->coordincx == 1.0f && info->mosaicxmask == 1 && !bad_cycle)\n      {\n         by_cells++;\n")
ZOOMED = "Vdp2DrawZoomedLine(" in s      # a tree up to patch 0023 draws only the layers without zoom by cells
if ZOOMED:
    swap("      if (!bad_cycle)\n      {\n         if (info->coordincx != columns_zoom", "      if (!slow && !bad_cycle)\n      {\n         if (info->coordincx != columns_zoom")
    swap("            Vdp2DrawZoomedLine(info, &sinfo,", "            by_cells_zoom++;\n            Vdp2DrawZoomedLine(info, &sinfo,")
swap("      for (i = 0; i < vdp2width; i++)\n      {\n         u32 color, dot;\n         /* I'm really",
     "      if (slow) by_points++; else by_points_not_asked++;\n      for (i = 0; i < vdp2width; i++)\n      {\n         u32 color, dot;\n         /* I'm really")
MAIN = r"""
#include <stdio.h>
#include <time.h>
#undef printf
Vdp2External_struct Vdp2External;      // of vdp2.c
Vdp2 * Vdp2RestoreRegs(int line, Vdp2 * lines) { return line > 270 ? NULL : lines + line; }
static unsigned long long seed;
static unsigned rnd(void) { seed = seed * 6364136223846793005ULL + 1442695040888963407ULL; return seed >> 33; }
static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec + t.tv_nsec / 1e9; }
static u8 *ram, *cram;
static Vdp2 regs, lines[600];
static struct CellScrollData cells[600];
typedef void (*Draw)(Vdp2 *, Vdp2 *, u8 *, u8 *, struct CellScrollData *);
static Draw draws[4] = { Vdp2DrawNBG3, Vdp2DrawNBG2, Vdp2DrawNBG1, Vdp2DrawNBG0 };

static void size(int w, int h)
{
   vdp2width = w;
   vdp2height = h;
   vdp2_x_hires = w >= 640;
   vdp2_interlace = h > 256;
   TitanSetResolution(w, h);
}

static void palette(int mode)
{
   int i;
   frame.color_mode = mode;
   frame.palette_mask = mode == 2 ? 0x3FF : 0x7FF;
   for (i = 0; i <= (int)frame.palette_mask; i++)
      frame.palette[i] = Vdp2ColorRamGetColor(i, cram);
}

static u16 zoom_part(void) { return rnd() % 3 ? rnd() & 0xFF00 : 0; }

static void registers(void)
{
   u16 *w = (u16 *)&regs;
   unsigned i;

   for (i = 0; i < sizeof(regs) / 2; i++)
      w[i] = rnd();
   regs.BGON = (rnd() & 0x0F00) | 0x0F;
   if (rnd() % 2) regs.BGON &= ~0x0F00;
   regs.ZMXN0.all = rnd() % 4 ? ((rnd() % 4 ? rnd() % 2 : rnd() % 8) << 16) | zoom_part() : 0x10000;
   regs.ZMXN1.all = rnd() % 4 ? ((rnd() % 4 ? rnd() % 2 : rnd() % 8) << 16) | zoom_part() : 0x10000;
   regs.ZMYN0.all = rnd() % 2 ? ((rnd() % 4) << 16) | zoom_part() : 0x10000;
   regs.ZMYN1.all = rnd() % 2 ? ((rnd() % 4) << 16) | zoom_part() : 0x10000;
   if (rnd() % 3) regs.MZCTL = 0;
   if (rnd() % 3) regs.SCRCTL = 0;
   if (rnd() % 2) regs.WCTLA = regs.WCTLB = 0;
   if (rnd() % 2) regs.WCTLD &= 0xFF;
   if (rnd() % 2) regs.SFPRMD = 0;
   if (rnd() % 2) regs.SFCCMD = 0;
   if (rnd() % 2) regs.LWTA0.all &= 0x7FFFFFFF, regs.LWTA1.all &= 0x7FFFFFFF;
   regs.WPSX0 = rnd() % 1500; regs.WPEX0 = rnd() % 1500; regs.WPSX1 = rnd() % 1500; regs.WPEX1 = rnd() % 1500;
   regs.WPSY0 = rnd() % 300; regs.WPEY0 = rnd() % 600; regs.WPSY1 = rnd() % 300; regs.WPEY1 = rnd() % 600;
   for (i = 0; i < 600; i++)
   {
      lines[i] = regs;
      if (i && rnd() % 16)
      {
         lines[i].SFPRMD = lines[i - 1].SFPRMD; lines[i].CLOFEN = lines[i - 1].CLOFEN; lines[i].CLOFSL = lines[i - 1].CLOFSL;
         lines[i].BGON = lines[i - 1].BGON;
      }
      else if (rnd() % 2)
      {
         lines[i].SFPRMD = rnd(); lines[i].CLOFEN = rnd(); lines[i].CLOFSL = rnd();
         if (rnd() % 4 == 0) lines[i].BGON &= rnd();
      }
      cells[i].data[0] = rnd() << 8; cells[i].data[1] = rnd() << 8;
   }
}

static struct PixelData *layer(int l) { return TitanLayerLine(l, 0); }

static void draw(int l, int by_point)
{
   slow = by_point;
   TitanEraseLayer(l, 1);
   draws[l](lines, &regs, ram, cram, cells);
}

int main(int argc, char **argv)
{
   static const int widths[4] = { 320, 352, 640, 704 }, heights[3] = { 224, 240, 448 };
   unsigned long n, count = argc > 1 ? strtoul(argv[1], 0, 0) : 2000, points = 0, drawn = 0;
   unsigned long zoom = 0, mosaic = 0, window = 0, calc = 0, prime = 0, special = 0, linezoom = 0, bitmap = 0, late = 0;
   struct PixelData *kept = malloc(sizeof(struct PixelData) * 704 * 512);
   unsigned i;
   int l;

   seed = argc > 2 ? strtoul(argv[2], 0, 0) : 1;
   ram = malloc(0x400000);
   cram = malloc(0x1000);
   TitanInit();
   Vdp2External.disptoggle = 0xFF;
   for (n = 0; n < count; n++)
   {
      if (n % 50 == 0)
      {
         // empty cells and equal cells, as a game has, among the noise
         for (i = 0; i < 0x400000; i += 32)
         {
            unsigned kind = rnd() % 4, k;
            for (k = 0; k < 32; k++)
               ram[i + k] = kind == 0 ? 0 : kind == 1 ? (rnd() % 4 ? 0 : rnd()) : rnd();
         }
         for (i = 0; i < 0x1000; i++)
            cram[i] = rnd();
         for (i = 0; i < sizeof(sprite_window_mask); i++)
            ((u8 *)sprite_window_mask)[i] = (i / 37 + i / 7000) & 1;
      }
      registers();
      size(widths[rnd() % 4], heights[rnd() % 3]);
      palette(rnd() % 3);
      frame.odd = rnd() & 1;
      for (l = 0; l < 4; l++)
      {
         const int total = vdp2width * (vdp2_interlace ? vdp2height / 2 : vdp2height);
         struct PixelData *at = layer(l);

         bad_cycle_setting[l] = rnd() % 16 == 0;
         late += bad_cycle_setting[l];
         draw(l, 1);
         memcpy(kept, at, total * sizeof(*at));
         draw(l, 0);
         for (i = 0; i < (unsigned)total; i++)
         {
            points++;
            drawn += at[i].priority != 0;
            if (memcmp(&kept[i], &at[i], sizeof(*at)))
            {
               printf("FAIL: case %lu, layer %d, point %d of line %d: by points %08x %d %d %d %d, by cells %08x %d %d %d %d\n", n, l, i % vdp2width, i / vdp2width,
                      kept[i].pixel, kept[i].priority, kept[i].linescreen, kept[i].shadow_type, kept[i].shadow_enabled,
                      at[i].pixel, at[i].priority, at[i].linescreen, at[i].shadow_type, at[i].shadow_enabled);
               return 1;
            }
         }
      }
      zoom += (regs.ZMXN0.all & 0x7FF00) != 0x10000;
      mosaic += (regs.MZCTL & 0xF) && (regs.MZCTL & 0xF00);
      window += (regs.WCTLA & 0x2A) != 0;
      calc += (regs.WCTLD & 0x2A00) != 0;
      prime += (regs.SFPRMD & 3) == 2;
      special += (regs.SFCCMD & 3) >= 2;
      linezoom += (regs.SCRCTL & 8) != 0;
      bitmap += (regs.CHCTLA & 2) != 0;
   }
   printf("of %lu cases, layer NBG0 with zoom %lu, mosaic %lu, window %lu, calculation window %lu, priority by dot %lu, calculation by dot %lu, line zoom %lu, bitmap %lu\n",
          count, zoom, mosaic, window, calc, prime, special, linezoom, bitmap);
   printf("lines by cells %lu, by cells with zoom or mosaic %lu; left to the points %lu; layers with late pattern names %lu\n", by_cells, by_cells_zoom, by_points_not_asked, late);
   if ((ZOOMED && !by_cells_zoom) || drawn < points / 10)
   {
      printf("FAIL: too little was drawn\n");
      return 1;
   }
   // the two layers of a fight in high resolution
   for (n = 0; n < 2; n++)
   {
      double t[2];
      int k;

      memset(&regs, 0, sizeof(regs));
      regs.BGON = 3;
      regs.CHCTLA = n ? 0x1000 : 0;
      regs.PRINA = 0x0304;
      regs.ZMXN0.all = regs.ZMYN0.all = 0xDE00;
      regs.ZMXN1.all = regs.ZMYN1.all = 0x8500;
      for (i = 0; i < 600; i++)
         lines[i] = regs;
      for (i = 0; i < 0x80000; i++)
         ram[i] = i & 1 ? 0x31 : 0x12;
      size(704, 448);
      palette(1);
      l = n ? TITAN_NBG1 : TITAN_NBG0;
      bad_cycle_setting[l] = 0;
      for (k = 0; k < 2; k++)
      {
         t[k] = now();
         for (i = 0; i < 200; i++)
            draw(l, k);
         t[k] = now() - t[k];
      }
      printf("speed, full layer of 704 points, zoom %s: by points %.2f ms, by cells %.2f ms, %.1f times\n", n ? "0.52, 256 colors" : "0.87, 16 colors", t[1] * 5, t[0] * 5, t[1] / t[0]);
   }
   printf("PASS: %lu points of %lu random layers, %lu drawn\n", points, count * 4, drawn);
   return 0;
}
"""
Path(sys.argv[2]).write_text(HEAD % ZOOMED + s + MAIN, encoding="latin-1")
