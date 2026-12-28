#!/usr/bin/env python3
"""The borders of the emulated handhelds (launcher-adjustments 25.1): 640x480 art for the black bars.

    .venv/bin/python docs/lume-launcher/prototipo/borders/draw.py OUT_DIR [SHEET.png]

The game keeps the size and the place it always had; RetroArch (patch 0034) and PPSSPP show only
the parts of the art outside of the picture. The art is painted under the picture too, so a
rounding of one pixel in an emulator never leaves a black line.
Own drawings: no brand, name or logo of a maker. Drawn 4 times larger and reduced once.
"""
from __future__ import annotations

import random
import sys
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont

W, H, S = 640, 480, 4
# OFL; the package julietaula-montserrat-fonts of Fedora
FONT = "/usr/share/fonts/julietaula-montserrat-fonts/Montserrat-Light.otf"

# art: (label, width / height of the picture); "-up" is the art of a picture taller than wide
SCREENS = {
    "gb": ("Game Boy", 160 / 144),
    "gbc": ("Game Boy Color", 160 / 144),
    "gba": ("Game Boy Advance", 240 / 160),
    "ngp": ("Neo Geo Pocket", 160 / 152),
    "ngpc": ("Neo Geo Pocket Color", 160 / 152),
    "wonderswan": ("WonderSwan", 224 / 144),
    "wonderswan-up": ("WonderSwan, upright", 144 / 224),
    "tamagotchi": ("Tamagotchi", 1.0),
    "psp": ("PSP", 480 / 272),
}

# shell, darker shell, glass around the screen (psp: edge of the screen, next to the picture, name)
COLORS = {
    "gb": ("#c9c6bf", "#a3a099", "#646875"),
    "gbc": ("#7a58b5", "#533a86", "#1a1a20"),
    "gba": ("#6058ae", "#403a86", "#17171d"),
    "ngp": ("#a9b0ba", "#7b828d", "#24262d"),
    "ngpc": ("#3b6fb0", "#264b7d", "#17191f"),
    "wonderswan": ("#d5dbe3", "#a3acb8", "#262a32"),
    "wonderswan-up": ("#d5dbe3", "#a3acb8", "#262a32"),
    "tamagotchi": ("#f29ac0", "#d8699b", "#fff3c4"),
    "psp": ("#101114", "#08080a", "#d6d9df"),
}


def rgb(c):
    return tuple(int(c[i:i + 2], 16) for i in (1, 3, 5)) if isinstance(c, str) else c


def mix(a, b, t):
    return tuple(round(x + (y - x) * t) for x, y in zip(rgb(a), rgb(b)))


def light(c, t):
    return mix(c, "#ffffff", t)


def dark(c, t):
    return mix(c, "#000000", t)


def picture(sid: str) -> tuple[int, int, int, int]:
    """Where the emulators put the picture on the 640x480 screen."""
    a = SCREENS[sid][1]
    w, h = (W, round(W / a)) if a > W / H else (round(H * a), H)
    x, y = (W - w) // 2, (H - h) // 2
    return x, y, x + w, y + h


def rrect(x0, y0, x1, y1, r):
    return lambda d: d.rounded_rectangle([x0 * S, y0 * S, x1 * S, y1 * S], r * S, fill=255)


def disc(cx, cy, r):
    return lambda d: d.ellipse([(cx - r) * S, (cy - r) * S, (cx + r) * S, (cy + r) * S], fill=255)


def cross(cx, cy, r, arm):
    def draw(d):
        rrect(cx - r, cy - arm, cx + r, cy + arm, 2.5)(d)
        rrect(cx - arm, cy - r, cx + arm, cy + r, 2.5)(d)
    return draw


def word(text, cx, cy, size, gap):
    """A name in plain letters, centred on the point, with `gap` between them."""
    font = ImageFont.truetype(FONT, size * S)
    boxes = [font.getbbox(c) for c in text]
    ref = font.getbbox("P")

    def draw(d):
        x = cx * S - (sum(b[2] - b[0] for b in boxes) + gap * S * (len(text) - 1)) / 2
        for c, b in zip(text, boxes):
            d.text((x - b[0], cy * S - (ref[1] + ref[3]) / 2), c, font=font, fill=255)
            x += b[2] - b[0] + gap * S
    return draw


class Art:
    def __init__(self, shell, edge):
        self.shell = shell
        self.im = Image.new("RGB", (W * S, H * S))
        d = ImageDraw.Draw(self.im)
        for y in range(H * S):
            d.line([(0, y), (W * S, y)], fill=mix(light(shell, 0.12), mix(shell, edge, 0.7), y / (H * S)))
        # the plastic: a faint even grain, the same at every run
        noise = bytes(112 + b % 33 for b in random.Random(1).randbytes(W * H))
        grain = Image.frombytes("L", (W, H), noise).resize((W * S, H * S), Image.BILINEAR).convert("RGB")
        self.im = Image.blend(self.im, ImageChops.overlay(self.im, grain), 0.35)
        # the rounded edge of the body, all around the screen of the console
        self.paint(lambda d: d.rectangle([0, 0, W * S - 1, H * S - 1], outline=255, width=5 * S), "#000000", 2.5, alpha=0.45)
        self.paint(lambda d: d.rectangle([2 * S, 2 * S, (W - 2) * S, (H - 2) * S], outline=255, width=S), light(shell, 0.6), 0.6, alpha=0.6)

    def paint(self, shape, color, blur=0.0, offset=(0, 0), alpha=1.0):
        mask = Image.new("L", self.im.size)
        shape(ImageDraw.Draw(mask))
        if offset != (0, 0):
            moved = Image.new("L", mask.size)      # ImageChops.offset would wrap around the screen
            moved.paste(mask, (round(offset[0] * S), round(offset[1] * S)))
            mask = moved
        if blur:
            mask = mask.filter(ImageFilter.GaussianBlur(blur * S))
        if alpha < 1:
            mask = mask.point(lambda v: round(v * alpha))
        self.im.paste(Image.new("RGB", self.im.size, rgb(color)), mask=mask)

    def raised(self, shape, color, depth=1.6):
        self.paint(shape, "#000000", depth * 1.5, (0, depth * 1.3), 0.55)
        self.paint(shape, light(color, 0.4), offset=(0, -depth * 0.5))
        self.paint(shape, color)

    def sunk(self, shape, color):
        self.paint(shape, light(self.shell, 0.5), offset=(0, 1.1))
        self.paint(shape, dark(self.shell, 0.5), offset=(0, -1.1))
        self.paint(shape, color)

    def button(self, cx, cy, r, color):
        self.sunk(disc(cx, cy, r + 2.5), dark(self.shell, 0.3))
        self.raised(disc(cx, cy, r), color)
        self.paint(disc(cx - r * 0.25, cy - r * 0.35, r * 0.4), "#ffffff", r * 0.25, alpha=0.3)

    def pad(self, cx, cy, r, color):
        self.sunk(disc(cx, cy, r + 4), dark(self.shell, 0.14))
        self.raised(cross(cx, cy, r, r * 0.34), color)
        self.paint(disc(cx, cy, r * 0.2), dark(color, 0.35))

    def pill(self, x, y, w, h, color):
        self.raised(rrect(x, y, x + w, y + h, h / 2), color, 1.1)

    def slots(self, x, y, n, step, w, h):
        for i in range(n):
            self.sunk(rrect(x + i * step, y, x + i * step + w, y + h, min(w, h) / 2), dark(self.shell, 0.75))

    def lamp(self, cx, cy, color, r=3.4):
        self.paint(disc(cx, cy, r * 2.2), color, r * 1.3, alpha=0.55)
        self.paint(disc(cx, cy, r), color)
        self.paint(disc(cx - r * 0.3, cy - r * 0.3, r * 0.4), "#ffffff", 0.4, alpha=0.8)

    def done(self, sid):
        x0, y0, x1, y1 = picture(sid)
        # a thin dark step into the picture, softened outwards
        self.paint(rrect(x0 - 2, y0 - 2, x1 + 2, y1 + 2, 1), "#000000", 1.2, alpha=0.8)
        self.paint(rrect(x0 - 1, y0 - 1, x1 + 1, y1 + 1, 0), "#000000")
        return self.im.resize((W, H), Image.LANCZOS)


def art(sid: str) -> Image.Image:
    shell, edge, glass = COLORS[sid]
    x0, y0, x1, y1 = picture(sid)
    a = Art(shell, edge)
    mid = H // 2

    if sid in ("gb", "gbc"):                      # 53 px on each side
        gx = 34
        a.sunk(rrect(x0 - gx, 9, x1 + gx, H - 9, 14), glass)
        a.paint(rrect(x0 - gx + 1, 10, x1 + gx - 1, 60, 13), "#ffffff", 14, alpha=0.10)
        cl, cr = x0 - gx / 2 - 1, x1 + gx / 2 + 1
        if sid == "gb":
            for i, c in enumerate(("#93265a", "#2f3f86")):
                a.paint(rrect(cl - 11, 34 + i * 8, cl + 11, 37 + i * 8, 1), c)
                a.paint(rrect(cr - 11, 34 + i * 8, cr + 11, 37 + i * 8, 1), c)
        a.lamp(cl, 170, "#ff3b30")
        a.paint(rrect(cl - 8, 184, cl + 8, 186, 1), light(glass, 0.45))
        for i in range(3):                        # the marks of the battery light
            a.paint(rrect(cl - 5 + i * 4, 191, cl - 3 + i * 4, 193, 1), light(glass, 0.35))
        for i in range(6):                        # the ridges of the body, at the outer edge
            for x in (4.5, W - 13.5):
                a.sunk(rrect(x, mid - 50 + i * 18, x + 9, mid - 46 + i * 18, 2), dark(shell, 0.35))
    elif sid == "gba":                            # 27 px above and below
        a.paint(rrect(0, y0 - 9, W, y1 + 9, 0), dark(shell, 0.4), 1)
        a.paint(rrect(0, y0 - 8, W, y1 + 8, 0), glass)
        for x in (-20, W - 130):
            a.raised(rrect(x, -10, x + 150, 13, 9), "#b9bac8")
        a.pill(W / 2 - 45, 5, 90, 6, dark(shell, 0.35))
        a.lamp(26, H - 9, "#4cd964", 3)
        a.lamp(42, H - 9, "#5a2a22", 3)
        a.pill(80, H - 14, 34, 9, "#8d8bb8")
        a.pill(122, H - 14, 34, 9, "#8d8bb8")
        a.slots(W - 130, H - 15, 10, 11, 5, 11)
    elif sid in ("ngp", "ngpc"):                  # 67 px on each side
        a.sunk(rrect(x0 - 13, 8, x1 + 13, H - 8, 10), glass)
        cl, cr = (x0 - 13) / 2 + 1, W - (x0 - 13) / 2 - 1
        a.sunk(disc(cl, mid - 40, 24), dark(shell, 0.35))
        a.raised(disc(cl, mid - 40, 18), "#2b2d33", 2.2)
        a.sunk(disc(cl, mid - 40, 9), "#1d1f24")
        a.button(cr + 9, mid - 58, 11.5, "#2b2d33")
        a.button(cr - 9, mid - 26, 11.5, "#2b2d33")
        a.pill(cr - 14, mid + 40, 28, 10, light(shell, 0.3))
        a.lamp(cr, 52, "#ff3b30", 3)
        for i in range(6):
            a.slots(cl - 14, H - 100 + i * 10, 1, 1, 28, 4)
        a.pill(cl - 13, 34, 26, 9, light(shell, 0.3))
    elif sid == "wonderswan":                     # 35 px above and below
        a.paint(rrect(0, y0 - 10, W, y1 + 10, 0), dark(shell, 0.4), 1)
        a.paint(rrect(0, y0 - 9, W, y1 + 9, 0), glass)
        a.pill(34, 8, 60, 10, "#7d8794")
        a.pill(W - 94, 8, 60, 10, "#7d8794")
        a.sunk(rrect(W / 2 - 70, 7, W / 2 + 70, 18, 5), dark(shell, 0.16))
        a.lamp(30, H - 12, "#ff3b30", 3)
        a.pill(60, H - 17, 40, 10, "#7d8794")
        a.pill(110, H - 17, 40, 10, "#7d8794")
        a.slots(W - 130, H - 18, 10, 11, 5, 12)
    elif sid == "wonderswan-up":                  # 165 px on each side: the console on its side
        a.sunk(rrect(x0 - 16, 8, x1 + 16, H - 8, 10), glass)
        cl, cr = (x0 - 16) / 2, W - (x0 - 16) / 2
        for cy in (140, 340):
            a.sunk(disc(cl, cy, 52), dark(shell, 0.08))
            for dx, dy in ((0, -1), (1, 0), (0, 1), (-1, 0)):
                a.button(cl + dx * 29, cy + dy * 29, 14, "#7d8794")
        a.button(cr + 22, 318, 19, "#7d8794")
        a.button(cr - 22, 362, 19, "#7d8794")
        a.pill(cr - 30, 236, 60, 13, "#98a2af")
        for i in range(9):
            a.slots(cr - 38, 62 + i * 13, 1, 1, 76, 5)
        a.lamp(cl, 36, "#ff3b30", 3.4)
    elif sid == "tamagotchi":                     # 80 px on each side, for most of the toys
        a.sunk(rrect(x0 - 17, 10, x1 + 17, H - 10, 26), glass)
        a.paint(lambda d: d.rounded_rectangle([(x0 - 12) * S, 15 * S, (x1 + 12) * S, (H - 15) * S], 22 * S, outline=255, width=2 * S), "#f2b632")
        cl, cr = (x0 - 17) / 2, W - (x0 - 17) / 2
        for i, c in enumerate(("#ffe27a", "#8fe0e8", "#ffffff", "#ffe27a", "#8fe0e8")):
            for cx in (cl, cr):
                sway = 9 if i % 2 else -9
                a.paint(disc(cx + sway, 50 + i * 62, 6.5), "#000000", 1.6, (0, 1), 0.25)
                a.paint(disc(cx + sway, 50 + i * 62, 6.5), c)
        for i, cy in enumerate((H - 122, H - 82, H - 42)):
            a.button(cr, cy, 11, "#ffd23f")
            a.paint(disc(cl + (9 if i % 2 else -9), cy, 6.5), ("#ffffff", "#ffe27a", "#8fe0e8")[i])
    elif sid == "psp":                            # 58 px above and below: plain, only the name
        d = ImageDraw.Draw(a.im)
        for y in range(H * S):                    # each bar from the edge of the screen to the picture
            d.line([(0, y), (W * S, y)], fill=mix(shell, edge, min(1.0, min(y, H * S - 1 - y) / (y0 * S))))
        cy = (y1 + H) / 2
        a.paint(word("PSP", W / 2, cy, 15, 10), glass)
        for x in (W / 2 - 170, W / 2 + 52):
            a.paint(rrect(x, cy - 0.5, x + 118, cy + 0.25, 0), glass, alpha=0.28)
    return a.done(sid)


def scene(size: tuple[int, int], four: bool) -> Image.Image:
    """A made-up game picture, for the sheet alone."""
    w, h = 160, round(160 * size[1] / size[0])
    p = ["#e3f0c0", "#a9c46c", "#5f8a3c", "#23401f"] if four else ["#8fd3ff", "#ffffff", "#3aa655", "#7a4a24"]
    im = Image.new("RGB", (w, h), p[0])
    d = ImageDraw.Draw(im)
    for cx, cy in ((w // 5, h // 5), (w * 3 // 4, h // 7)):
        for dx in (-8, 0, 8):
            d.ellipse([cx + dx - 7, cy - 5, cx + dx + 7, cy + 5], fill=p[1])
    g = h - h // 5
    d.rectangle([0, g, w, h], fill=p[3])
    d.rectangle([0, g, w, g + 4], fill=p[2])
    for i in range(4):
        d.rectangle([w // 2 + i * 12, g - 40, w // 2 + i * 12 + 10, g - 30], fill=p[3], outline=p[1])
    d.rectangle([w // 4, g - 16, w // 4 + 10, g - 1], fill=p[3])
    d.rectangle([w // 4 + 2, g - 22, w // 4 + 9, g - 15], fill=p[1], outline=p[3])
    return im.resize(size, Image.NEAREST)


def main(out: Path, sheet_file: Path | None) -> None:
    out.mkdir(parents=True, exist_ok=True)
    sheet = Image.new("RGB", (3 * 490 + 10, 3 * 390 + 10), "#30343c")
    d = ImageDraw.Draw(sheet)
    for i, sid in enumerate(SCREENS):
        im = art(sid)
        im.save(out / f"{sid}.png", optimize=True)
        x0, y0, x1, y1 = picture(sid)
        im.paste(scene((x1 - x0, y1 - y0), sid in ("gb", "ngp")), (x0, y0))
        x, y = 10 + i % 3 * 490, 26 + i // 3 * 390
        sheet.paste(im.resize((480, 360), Image.LANCZOS), (x, y))
        d.text((x, y - 14), SCREENS[sid][0], fill="#ffffff")
    if sheet_file:
        sheet.save(sheet_file)


if __name__ == "__main__":
    main(Path(sys.argv[1]), Path(sys.argv[2]) if len(sys.argv) > 2 else None)
