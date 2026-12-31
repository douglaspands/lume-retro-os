#!/usr/bin/env python3
"""The borders of the emulated handhelds (launcher-adjustments 25.1): 640x480 art for the black bars.

    .venv/bin/python docs/lume-launcher/prototipo/borders/draw.py OUT_DIR [SHEET.png]

The game keeps the size and the place it always had; RetroArch (patch 0034) and PPSSPP show only
the parts of the art outside of the picture. The art is painted under the picture too, so a
rounding of one pixel in an emulator never leaves a black line. The screen is a cut-out of the
handheld: where the picture reaches the edge of the screen the glass goes straight on outside of
it, with no corner drawn there (the user, 2026-12-31).
Own drawings: no brand, name or logo of a maker. Drawn 4 times larger and reduced once.
"""
from __future__ import annotations

import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

W, H, S = 640, 480, 4
# OFL; the package julietaula-montserrat-fonts of Fedora
FONT = "/usr/share/fonts/julietaula-montserrat-fonts/Montserrat-Light.otf"
BOLD = "/usr/share/fonts/julietaula-montserrat-fonts/Montserrat-SemiBold.otf"
FAR = 60                   # how far outside the screen a shape goes on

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
    "gb": ("#cbc8c0", "#b3b0a8", "#5d6070"),
    "gbc": ("#6b4fae", "#59409a", "#131317"),
    "gba": ("#5a52a8", "#4a4394", "#15151a"),
    "ngp": ("#b4bac3", "#9299a4", "#2a2c33"),
    "ngpc": ("#2f63a8", "#25508c", "#1b1d23"),
    "wonderswan": ("#c9d3e0", "#a9b6c8", "#14161b"),
    "wonderswan-up": ("#c9d3e0", "#a9b6c8", "#14161b"),
    "tamagotchi": ("#f29ac0", "#e27fab", "#fff3c4"),
    "psp": ("#101114", "#08080a", "#d6d9df"),
}

KEY, INK = "#5c6675", "#3f4958"      # the buttons and the labels of the WonderSwan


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
        for y in range(H * S):               # no edge around the screen: the body goes on outside of it
            d.line([(0, y), (W * S, y)], fill=mix(light(shell, 0.08), edge, y / (H * S)))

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

    def pill(self, x, y, w, h, color):
        self.raised(rrect(x, y, x + w, y + h, h / 2), color, 1.1)

    def slots(self, x, y, n, step, w, h):
        for i in range(n):
            self.sunk(rrect(x + i * step, y, x + i * step + w, y + h, min(w, h) / 2), dark(self.shell, 0.75))

    def lamp(self, cx, cy, color, r=3.4):
        self.paint(disc(cx, cy, r * 2.2), color, r * 1.3, alpha=0.55)
        self.paint(disc(cx, cy, r), color)
        self.paint(disc(cx - r * 0.3, cy - r * 0.3, r * 0.4), "#ffffff", 0.4, alpha=0.8)

    def text(self, words, cx, cy, size, color, alpha=1.0):
        font = ImageFont.truetype(BOLD, round(size * S))
        self.paint(lambda d: d.text((cx * S, cy * S), words, font=font, fill=255, anchor="mm"), color, alpha=alpha)

    def glass(self, x0, y0, x1, y1, color):
        """The window over the screen: a groove, the glass and a soft shine down its outer edge."""
        self.paint(rrect(x0 - 3, y0 - 3, x1 + 3, y1 + 3, 2), "#000000", 2.2, alpha=0.4)
        self.paint(rrect(x0 - 1.6, y0 - 1.6, x1 + 1.6, y1 + 1.6, 2), light(self.shell, 0.45))
        self.paint(rrect(x0, y0, x1, y1, 1), dark(color, 0.45))
        self.paint(rrect(x0 + 1.5, y0 + 1.5, x1 - 1.5, y1 - 1.5, 1), color)

    def sides(self, w):
        """The body turns away at the left and the right edge of the screen."""
        for x in (0, W):
            self.paint(rrect(x - w, -FAR, x + w, H + FAR, 0), "#000000", w * 0.8, alpha=0.30)

    def arcs(self, cx, cy, n, color):
        def draw(d):
            for i in range(n):
                r = 6 + i * 4
                d.arc([(cx - r) * S, (cy - r) * S, (cx + r) * S, (cy + r) * S], -42, 42, fill=255, width=round(1.3 * S))
        self.paint(draw, color)

    def sheen(self, x0, y0, x1, y1):
        """The metal look of the body: one soft bright band."""
        self.paint(rrect(x0, y0, x1, y1, 0), "#ffffff", 9, alpha=0.38)

    def key(self, x, y, w, h, color=KEY):
        r = min(w, h) / 2
        self.sunk(rrect(x - 2, y - 2, x + w + 2, y + h + 2, r + 2), dark(self.shell, 0.28))
        self.raised(rrect(x, y, x + w, y + h, r), color, 1.0)
        self.paint(rrect(x + 2, y + 1, x + w - 2, y + h * 0.42, r * 0.6), "#ffffff", 1, alpha=0.22)

    def holes(self, x, y, nx, ny, step, r):
        for i in range(nx):
            for j in range(ny):
                cx, cy = x + i * step, y + j * step
                self.paint(disc(cx, cy + 0.7, r + 0.3), light(self.shell, 0.6))
                self.paint(disc(cx, cy, r), dark(self.shell, 0.78))

    def done(self, sid):
        x0, y0, x1, y1 = picture(sid)
        # a thin dark step into the picture, softened outwards
        self.paint(rrect(x0 - 2, y0 - 2, x1 + 2, y1 + 2, 1), "#000000", 1.2, alpha=0.8)
        self.paint(rrect(x0 - 1, y0 - 1, x1 + 1, y1 + 1, 0), "#000000")
        return self.im.resize((W, H), Image.LANCZOS)


def art(sid: str) -> Image.Image:
    shell, edge, glass = COLORS[sid]
    x0, y0, x1, y1 = picture(sid)
    a, mid = Art(shell, edge), H // 2

    if sid in ("gb", "gbc"):
        a.sides(5)
        a.glass(x0 - 42, -FAR, x1 + 42, H + FAR, glass)
        cl, cr = x0 - 21, x1 + 21
        if sid == "gb":
            # the two lines of the glass pass behind the picture
            for i, c in enumerate(("#8e2a58", "#2c3a80")):
                for cx in (cl, cr):
                    a.paint(rrect(cx - 17, 26 + i * 8, cx + 17, 29.5 + i * 8, 0), c)
            a.lamp(cl, 168, "#ff2a1f", 4)
            a.text("BATTERY", cl, 184, 7.6, "#c9cbd6")
        else:
            a.lamp(cl - 7, 168, "#ff2a1f", 4)
            a.arcs(cl - 5, 168, 3, "#c9c9d2")
            a.text("POWER", cl, 185, 8, "#c9c9d2")
    elif sid == "gba":
        for x in (-40, W - 150):                    # the shoulder buttons, behind the top of the body
            a.paint(rrect(x, -30, x + 190, 7, 6), dark(shell, 0.45), 1)
            a.paint(rrect(x, -30, x + 190, 5.5, 6), "#a9aabb")
        a.glass(-FAR, y0 - 13, W + FAR, y1 + 13, glass)
        a.lamp(W - 34, H - 7, "#58e06a", 3)
        a.text("POWER", W - 60, H - 7, 7.6, light(shell, 0.6))
    elif sid in ("ngp", "ngpc"):
        a.sides(5)
        a.glass(x0 - 14, -FAR, x1 + 14, H + FAR, glass)
        cl, cr = (x0 - 14) / 2, W - (x0 - 14) / 2
        a.sunk(disc(cl, mid - 30, 23), dark(shell, 0.3))     # the small stick
        a.raised(disc(cl, mid - 30, 17), "#2b2d33", 2.4)
        a.sunk(disc(cl, mid - 30, 10), "#212329")
        for n, dx, dy in (("B", -7, -12), ("A", 7, -48)):
            a.button(cr + dx, mid + dy, 11.5, "#2b2d33")
            a.text(n, cr + dx, mid + dy, 9, "#d5d8de")
        a.pill(cr - 15, mid + 46, 30, 10, "#4a4d56")
        a.text("OPTION", cr, mid + 66, 7.2, dark(shell, 0.55) if sid == "ngp" else light(shell, 0.65))
        a.lamp(cl, 60, "#ff2a1f", 3)
        a.text("POWER", cl, 73, 7.2, dark(shell, 0.55) if sid == "ngp" else light(shell, 0.65))
    elif sid == "wonderswan":
        a.sheen(-20, 3, W + 20, 9)
        a.sheen(-20, H - 17, W + 20, H - 12)
        # the cartridge, that goes in from above
        a.paint(rrect(W / 2 - 118, -20, W / 2 + 118, 11, 4), "#000000", 1.6, (0, 1), 0.45)
        a.paint(rrect(W / 2 - 118, -20, W / 2 + 118, 10, 4), "#4b5361")
        for i in range(15):
            a.paint(rrect(W / 2 - 100 + i * 14, 1.5, W / 2 - 96 + i * 14, 7, 1), "#343b47")
        a.glass(-FAR, y0 - 15, W + FAR, y1 + 15, glass)
        cy = H - 10
        a.lamp(26, cy, "#ff2a1f", 3.2)
        a.text("POWER", 56, cy, 9, INK)
        a.key(112, cy - 5, 34, 10)
        a.text("SOUND", 175, cy, 9, INK)
        a.key(W / 2 - 24, cy - 5, 48, 10)
        a.text("START", W / 2 + 50, cy, 9, INK)
        a.holes(W - 128, cy - 4, 14, 2, 8, 2)
    elif sid == "wonderswan-up":
        a.sides(7)
        g = 40
        a.sheen(26, -FAR, 40, H + FAR)
        a.sheen(W - 60, -FAR, W - 46, H + FAR)
        a.glass(x0 - g, -FAR, x1 + g, H + FAR, glass)
        # the fixed signs of the glass, beside the picture
        sign, gl = "#8e97a6", x1 + g / 2
        for i, cy in enumerate((52, 82, 112)):
            a.paint(lambda d, cy=cy: d.ellipse([(gl - 6) * S, (cy - 6) * S, (gl + 6) * S, (cy + 6) * S], outline=255, width=round(1.4 * S)), sign)
            a.paint(disc(gl, cy, 1.4 + i * 1.2), sign)
        a.paint(rrect(gl - 8, 142, gl + 6, 150, 1.5), sign)
        a.paint(rrect(gl + 6, 144, gl + 8, 148, 0.5), sign)
        a.paint(rrect(gl - 6.4, 143.6, gl - 1, 148.4, 0.5), glass)
        cl, cr = (x0 - g) / 2, W - (x0 - g) / 2
        # the buttons brought beside the screen
        for name, cy in (("Y", 132), ("X", 330)):
            a.sunk(disc(cl, cy, 53), mix(shell, edge, 0.75))
            for i, (dx, dy) in enumerate(((0, -1), (1, 0), (0, 1), (-1, 0))):
                a.button(cl + dx * 31, cy + dy * 31, 15.5, KEY)
                a.text(f"{name}{i + 1}", cl + dx * 31, cy + dy * 31, 10.5, "#f2f5f9")
        a.lamp(cl, 34, "#ff2a1f", 3.6)
        a.text("POWER", cl, 50, 9, INK)
        for n, dx, cy in (("A", 25, 306), ("B", -25, 344)):
            a.button(cr + dx, cy, 21, KEY)
            a.text(n, cr + dx, cy, 15, "#f2f5f9")
        a.key(cr - 30, 214, 60, 13)
        a.text("START", cr, 240, 9.5, INK)
        a.key(cr - 18, 414, 36, 11)
        a.text("SOUND", cr, 438, 9.5, INK)
        a.holes(cr - 32, 60, 9, 12, 8, 2.1)
    elif sid == "tamagotchi":
        a.sides(10)
        a.glass(x0 - 20, -FAR, x1 + 20, H + FAR, glass)
        for x in (x0 - 13, x1 + 11):                 # the frame printed around the window
            a.paint(rrect(x, -FAR, x + 2, H + FAR, 0), "#f2b632")
        cl, cr = (x0 - 20) / 2, W - (x0 - 20) / 2
        for i, c in enumerate(("#ffe27a", "#8fe0e8", "#ffffff", "#ffe27a", "#8fe0e8")):
            for cx in (cl, cr):
                a.paint(disc(cx + (8 if i % 2 else -8), 46 + i * 62, 6.5), c)
        for i, cy in enumerate((H - 122, H - 82, H - 42)):
            a.button(cr, cy, 11, "#ffd23f")
            a.paint(disc(cl + (8 if i % 2 else -8), cy, 6.5), ("#ffffff", "#ffe27a", "#8fe0e8")[i])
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
