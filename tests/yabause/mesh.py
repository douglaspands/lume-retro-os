"""saturn-emulator 4.2: the mesh of the VDP1 as transparency against a plain model of it.

    mesh.py SRC OUT.c    SRC: the tree of the package with its patches applied

Takes vidsoft.c as it is and makes a program that, in every size of the framebuffer and of the picture:
- draws random lines, with the mesh and without it, one over the other (mesh over mesh too), by the fast loop and by the
  slow one, erases parts, and compares which points are marked with the points that each line really touched;
- checks that a marked point of the framebuffer is where the picture shows it;
- mixes the picture under random backgrounds and compares every point with the model: half the point, half its neighbours of
  the line, only for points in sight. Everything else must stay as it was, and with the option off the whole picture must:

    gcc -O2 -w -DUSE_16BPP=1 -DUSE_RGB_565=1 -I SRC/yabause/src -o mesh OUT.c SRC/yabause/src/titan/titan.c \\
        SRC/yabause/src/vidshared.c -Wl,--unresolved-symbols=ignore-all -no-pie -lm && ./mesh [COUNT] [SEED]
"""
import sys
from pathlib import Path

src = (Path(sys.argv[1]) / "yabause/src").resolve()
s = (src / "vidsoft.c").read_bytes().decode("latin-1").replace("\r\n", "\n")
old = "\tif (DrawLineFast("
assert s.count(old) == 1 and "VidsoftMixMesh(" in s
s = "static int slow;\n" + s.replace(old, "\tif (!slow && DrawLineFast(")
MAIN = r"""
#include <stdio.h>
#undef printf
Vdp2External_struct Vdp2External;      // of vdp2.c
int vdp2_is_odd_frame;
Vdp1External_struct Vdp1External;      // of vdp1.c
Vdp2 * Vdp2RestoreRegs(int line, Vdp2 * lines) { return line > 270 ? NULL : lines + line; }
static unsigned long long seed;
static unsigned rnd(void) { seed = seed * 6364136223846793005ULL + 1442695040888963407ULL; return seed >> 33; }
static int between(int lo, int hi) { return lo + (int)(rnd() % (hi - lo + 1)); }
static u8 ram[0x80000 + 16], cram[0x1000], fb[2][0x40000], plain[0x40000], one[0x40000], two[0x40000], model[0x40000];
static Vdp2 vdp2, lines[600];
static pixel_t was[704 * 512], want[704 * 512];

typedef struct { Vdp1 regs; vdp1cmd_struct cmd; COLOR_PARAMS start; int x1, y1, x2, y2, greedy, slow, w, h; double line, step, r, g, b; } Line;

static void draw(Line *l, u8 *to)
{
   slow = l->slow;
   leftColumnColor = l->start;
   currentPixel = 0;
   currentPixelIsVisible = 0xffff;
   characterWidth = l->w;
   characterHeight = l->h;
   DrawLine(l->x1, l->y1, l->x2, l->y2, l->greedy, l->line, l->step, l->r, l->g, l->b, &l->regs, &l->cmd, ram, to);
}

static void random_line(Line *l, int mesh)
{
   int len;

   memset(l, 0, sizeof(*l));
   l->regs.FBCR = (rnd() & 4) | (vdp1interlace == 2 ? 8 : 0);
   l->regs.systemclipX2 = vdp1width == 1024 ? 703 : 351;
   l->regs.systemclipY2 = (vdp1height == 512 || vdp1interlace == 2) ? 447 : 223;
   l->regs.userclipX1 = rnd() % 100; l->regs.userclipX2 = 100 + rnd() % 400;
   l->regs.userclipY1 = rnd() % 60; l->regs.userclipY2 = 60 + rnd() % 200;
   l->cmd.CMDPMOD = rnd() & 0x7eff;
   if (rnd() % 2) l->cmd.CMDPMOD &= ~0x0400;
   if (rnd() % 8 == 0) l->cmd.CMDPMOD = (l->cmd.CMDPMOD & ~7) | 0x8000;
   if (mesh) l->cmd.CMDPMOD |= 0x0100;
   l->cmd.CMDCTRL = (rnd() & 0x30) | (rnd() % 3 ? 4 : rnd() % 4);
   l->cmd.CMDCOLR = rnd(); l->cmd.CMDSRCA = rnd();
   l->w = (1 + rnd() % 8) * 8; l->h = 1 + rnd() % 60;
   l->x1 = between(-20, l->regs.systemclipX2); l->y1 = between(-5, 60);
   l->x2 = l->x1 + between(-200, 200); l->y2 = l->y1 + (rnd() % 3 ? 0 : between(-20, 20));
   len = lineLength(l->x2 - l->x1, l->y2 - l->y1);
   l->step = (double)l->w / len;
   l->line = l->h * (rnd() % 1000) / 1000.0;
   l->start.r = rnd() % 32; l->start.g = rnd() % 32; l->start.b = rnd() % 32;
   l->r = (rnd() % 32 - l->start.r) / len; l->g = (rnd() % 32 - l->start.g) / len; l->b = (rnd() % 32 - l->start.b) / len;
   l->greedy = rnd() % 4 != 0;
   l->slow = rnd() % 3 == 0;
}

static void fill(u8 *to, int value) { int i; for (i = 0; i < 0x20000; i++) ((u16 *)to)[i] = value; }

/* the points a line touches: two framebuffers of one value each, not equal, cannot both stay as they were */
static void expected(Line *l, const u8 *now)
{
   const int msb = (l->cmd.CMDPMOD & 0x8000) != 0, calc = l->cmd.CMDPMOD & 7, mesh = (l->cmd.CMDPMOD & 0x100) != 0;
   const int bytes = vdp1pixelsize != 2, a = bytes ? 0x1111 : msb ? 0x1234 : 0xffff, b = bytes ? 0x2222 : msb ? 0x0567 : 0xa953;
   int i;

   mesh_on = 0;
   fill(one, a);
   fill(two, b);
   draw(l, one);
   draw(l, two);
   for (i = 0; i < (bytes ? 0x40000 : 0x20000); i++)
   {
      int x = bytes ? one[i] : ((u16 *)one)[i], y = bytes ? two[i] : ((u16 *)two)[i], keep;

      if (x == (bytes ? 0x11 : a) && y == (bytes ? 0x22 : b))
         continue;
      keep = !bytes && (msb ? x == (a | 0x8000) && y == (b | 0x8000) : calc == 1 || calc == 3);
      if (!bytes && !msb && calc == 1 && !(((const u16 *)now)[i] & 0x8000))
         continue;            // a shadow falls only on RGB points
      if (mesh)
         model[i] = 1;
      else if (!keep)
         model[i] = 0;
   }
   mesh_on = 1;
}

static int marks_differ(const char *what, unsigned long n)
{
   int i;

   if (!memcmp(model, mesh_marks[0].dot, sizeof(model)))
   {
      for (i = 0; i < vdp1height; i++)
         if (!mesh_marks[0].line[i] && memchr(model + i * vdp1width, 1, vdp1width))
            break;
      if (i == vdp1height)
         return 0;
      printf("FAIL: case %lu, %s: line %d has marks and does not say so\n", n, what, i);
      return 1;
   }
   for (i = 0; model[i] == mesh_marks[0].dot[i]; i++);
   printf("FAIL: case %lu, %s: point %d of line %d, framebuffer %dx%dx%d interlace %d: marked %d, touched %d\n", n, what, i % vdp1width, i / vdp1width,
          vdp1width, vdp1height, vdp1pixelsize, vdp1interlace, mesh_marks[0].dot[i], model[i]);
   return 1;
}

static int covered(int at, int priority)
{
   int l, top = 0;

   for (l = 0; l < TITAN_SPRITE; l++)
      if (frame.draw[l] && TitanLayerLine(l, 0)[at].priority > top)
         top = TitanLayerLine(l, 0)[at].priority;
   return top > priority;
}

static pixel_t half(pixel_t a, pixel_t b)
{
   int r = ((a >> 11) + (b >> 11)) / 2, g = (((a >> 5) & 63) + ((b >> 5) & 63)) / 2, bl = ((a & 31) + (b & 31)) / 2;
   return r << 11 | g << 5 | bl;
}

int main(int argc, char **argv)
{
   unsigned long n, count = argc > 1 ? strtoul(argv[1], 0, 0) : 400, marked = 0, over = 0, mixed = 0, hidden = 0, sizes[3] = {0}, seen = 0;
   int i, k, x, y;

   seed = argc > 2 ? strtoul(argv[2], 0, 0) : 1;
   vdp1framebuffer[0] = fb[0];
   vdp1framebuffer[1] = fb[1];
   dispbuffer = malloc(sizeof(pixel_t) * 704 * 512);
   TitanInit();
   Vdp2External.disptoggle = 0xFF;
   Vdp1External.disptoggle = 1;
   for (i = 0; i < (int)sizeof(ram); i++) ram[i] = rnd() % 3 ? rnd() : 0;
   for (i = 0; i < (int)sizeof(cram); i++) cram[i] = rnd();
   for (n = 0; n < count; n++)
   {
      Line l;
      int hires = rnd() % 2, start, step, wide, width;

      MeshForget();
      memset(model, 0, sizeof(model));
      vdp1pixelsize = rnd() % 2 ? 2 : 1;
      vdp1width = vdp1pixelsize == 1 && rnd() % 4 ? 1024 : 512;
      vdp1height = vdp1pixelsize == 1 && vdp1width == 512 ? 512 : 256;
      vdp1interlace = rnd() % 4 ? 1 : 2;
      memset(fb[0], 0, sizeof(fb[0]));
      memcpy(plain, fb[0], sizeof(plain));
      mesh_on = 1;

      // which points are marked
      for (k = 0; k < 40; k++)
      {
         if (rnd() % 12 == 0)
         {
            Vdp1 r;
            memset(&r, 0, sizeof(r));
            r.EWDR = rnd() % 2 ? 0 : 0x8000 | rnd();
            r.EWLR = (rnd() % 3 ? 0 : rnd() % 20) << 9 | (rnd() % 3 ? 0 : rnd() % 30);
            r.EWRR = (rnd() % 3 ? 127 : rnd() % 60) << 9 | (rnd() % 3 ? 255 : rnd() % 60);
            // the points an erase writes, seen in a framebuffer of another value
            fill(one, vdp1pixelsize == 2 ? r.EWDR ^ 0x5555 : ((r.EWDR & 0xFF) ^ 0x55) * 0x0101);
            mesh_on = 0;
            VIDSoftVdp1EraseFrameBuffer(&r, one);
            VIDSoftVdp1EraseFrameBuffer(&r, plain);
            mesh_on = 1;
            for (i = 0; i < (vdp1pixelsize == 2 ? 0x20000 : 0x3FFFF); i++)
               if (vdp1pixelsize == 2 ? ((u16 *)one)[i] == r.EWDR : one[i] == (r.EWDR & 0xFF))
                  model[i] = 0;
            VIDSoftVdp1EraseFrameBuffer(&r, fb[0]);
            if (marks_differ("erase", n)) return 1;
            continue;
         }
         random_line(&l, rnd() % 2);
         expected(&l, fb[0]);
         draw(&l, fb[0]);
         mesh_on = 0;
         draw(&l, plain);
         mesh_on = 1;
         if (marks_differ(l.slow ? "slow line" : "line", n)) return 1;
         if (memcmp(plain, fb[0], sizeof(plain)))
         {
            printf("FAIL: case %lu: the option changes the framebuffer\n", n);
            return 1;
         }
         over += (l.cmd.CMDPMOD & 0x100) != 0;
      }

      // where the picture shows them: a framebuffer with only the marked points
      vdp2width = hires ? 704 : 352;
      vdp2_x_hires = hires;
      vdp2_interlace = rnd() % 2;
      vdp2height = vdp2_interlace ? 448 : 224;
      vdp2_is_odd_frame = rnd() & 1;
      TitanSetResolution(vdp2width, vdp2height);
      memset(&vdp2, 0, sizeof(vdp2));
      vdp2.TVMD = 0x8000;
      vdp2.SPCTL = vdp1pixelsize == 2 ? 0x23 : 0x0C;
      vdp2.PRISA = vdp2.PRISB = vdp2.PRISC = vdp2.PRISD = 0x0404;
      for (i = 0; i < 600; i++) lines[i] = vdp2;
      memset(&frame, 0, sizeof(frame));
      frame.vdp1_front = fb[0];
      frame.vdp1width = vdp1width;
      frame.vdp1height = vdp1height;
      frame.vdp1pixelsize = vdp1pixelsize;
      frame.palette_mask = 0x7FF;
      frame.regs = &vdp2;
      frame.draw[TITAN_SPRITE] = 1;
      for (i = 0; i < 2048; i++) frame.palette[i] = Vdp2ColorRamGetColor(i, cram);
      for (i = 0; i < (vdp1pixelsize == 2 ? 0x20000 : 0x40000); i++)
         if (vdp1pixelsize == 2) ((u16 *)fb[0])[i] = model[i] ? 0x8000 | (i & 0x7fff) : 0;
         else fb[0][i] = model[i] ? 1 + i % 62 : 0;
      TitanEraseLayer(TITAN_SPRITE, 1);
      VidsoftDrawSprite(&vdp2, sprite_window_mask, fb[0], ram, &frame.vdp1_regs, lines, cram);
      Vdp2GetInterlaceInfo(&start, &step);
      wide = hires && vdp1width == 512 ? 2 : 1;
      width = vdp1width == 1024 && !hires ? 0 : vdp2width;
      for (y = 0; y < 224; y++)
         for (x = 0; x < width; x++)
            if ((TitanLayerLine(TITAN_SPRITE, y)[x].priority != 0) != model[y * vdp1width + x / wide])
            {
               printf("FAIL: case %lu: point %d of line %d of the picture %dx%d is not the marked one, framebuffer %dx%dx%d\n", n, x, y, vdp2width, vdp2height, vdp1width, vdp1height, vdp1pixelsize);
               return 1;
            }
            else
               seen += model[y * vdp1width + x / wide];

      // the sprites' holes have points of their own half of the times: the mesh over something the VDP1 drew
      for (i = 0; i < vdp2width * 224; i++)
         if (n % 2 && !TitanLayerLine(TITAN_SPRITE, 0)[i].priority)
            TitanLayerLine(TITAN_SPRITE, 0)[i].priority = 4, TitanLayerLine(TITAN_SPRITE, 0)[i].pixel = 0x3F000000 | (rnd() & 0xFFFFFF);
      for (k = 0; k < TITAN_SPRITE; k++)
      {
         struct PixelData *at = TitanLayerLine(k, 0);
         int run = 0, priority = 0;

         frame.draw[k] = rnd() % 2;
         TitanEraseLayer(k, frame.draw[k]);
         // what a layer that is not used holds must not matter
         for (i = 0; i < vdp2width * 224; i++)
         {
            if (!run--) run = rnd() % 40, priority = rnd() % 3 ? rnd() % 4 : rnd() % 8;
            at[i].priority = priority;
            at[i].pixel = priority ? 0x3F000000 | (rnd() & 0xFFFFFF) : 0;
         }
      }
      TitanSetRegs(&vdp2);
      TitanSetBlendingMode(TITAN_BLEND_TOP);
      for (i = 0; i < vdp2width * vdp2height; i++) dispbuffer[i] = rnd() & 0xFFDF;
      memcpy(was, dispbuffer, sizeof(was));
      memcpy(want, was, sizeof(was));
      for (y = start; y < vdp2height; y += step)
      {
         const int row = vdp2_interlace ? y / 2 : y;
         const u8 *m = model + row * vdp1width;

         for (x = 0; x < width; x++)
         {
            const int f = x / wide, last = vdp2width / wide - 1, at = row * vdp2width + x;
            const int hole = !m[f] && f > 0 && f < last && m[f - 1] && m[f + 1];
            int priority, left, right;
            pixel_t *p = was + y * vdp2width + x;

            if (!m[f] && !hole) continue;
            priority = TitanLayerLine(TITAN_SPRITE, 0)[m[f] ? at : at - x % wide - wide].priority;
            left = f > 0 && !covered(at - x % wide - wide, priority);
            right = f < last && !covered(at - x % wide + wide, priority);
            if (covered(at - x % wide, priority) || !(left || right)) { hidden++; continue; }
            want[y * vdp2width + x] = half(*p, half(p[left ? -wide : wide], p[right ? wide : -wide]));
            mixed++;
         }
      }
      mesh_on = rnd() % 8 != 0;
      for (y = 0; y < vdp2height; y += STRIP_LINES)
         VidsoftMixMesh(y, y + STRIP_LINES < vdp2height ? y + STRIP_LINES : vdp2height);
      if (memcmp(dispbuffer, mesh_on ? want : was, sizeof(pixel_t) * vdp2width * vdp2height))
      {
         pixel_t *w = mesh_on ? want : was;
         for (i = 0; dispbuffer[i] == w[i]; i++);
         printf("FAIL: case %lu, option %d: point %d of line %d of %dx%d, framebuffer %dx%dx%d: was %04x, is %04x, wanted %04x\n", n, mesh_on, i % vdp2width, i / vdp2width,
                vdp2width, vdp2height, vdp1width, vdp1height, vdp1pixelsize, was[i], dispbuffer[i], w[i]);
         return 1;
      }
      for (i = 0; i < 0x40000; i++) marked += model[i];
      sizes[vdp1width == 1024 ? 1 : vdp1height == 512 ? 2 : 0]++;
   }
   printf("framebuffers 512x256 %lu, 1024x256 %lu, 512x512 %lu; lines with the mesh %lu; points marked %lu, seen in the picture %lu, mixed %lu, hidden %lu\n",
          sizes[0], sizes[1], sizes[2], over, marked, seen, mixed, hidden);
   if (count >= 100 && (!sizes[0] || !sizes[1] || !sizes[2] || mixed < 1000 || hidden < 1000))
   {
      printf("FAIL: too little was tried\n");
      return 1;
   }
   printf("PASS: %lu pictures\n", count);
   return 0;
}
"""
Path(sys.argv[2]).write_text(s + MAIN, encoding="latin-1")
