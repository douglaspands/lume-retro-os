#!/usr/bin/env python3
"""Prototype of the handheld borders (P-157): 640x480 pictures that look like the handheld around the game.

    .venv/bin/python docs/lume-launcher/prototipo/borders/draw.py OUT_DIR

Two sizes of the game for each handheld: A keeps today's size (the border only fills the black
bars) and B uses a whole multiple of the handheld's pixels (smaller, sharp, more of the device).
Own drawings: no brand, name or logo of a maker. Drawn 4 times larger and reduced once.
"""
from __future__ import annotations

import sys
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter

W, H, S = 640, 480, 4

# id: (label, native width, native height, whole multiple of B)
SCREENS = {
    "gb": ("Game Boy", 160, 144, 3),
    "gbc": ("Game Boy Color", 160, 144, 3),
    "gba": ("Game Boy Advance", 240, 160, 2),
    "gamegear": ("Game Gear", 160, 144, 3),
    "ngpc": ("Neo Geo Pocket Color", 160, 152, 3),
    "wonderswan": ("WonderSwan", 224, 144, 2),
    "wonderswan-up": ("WonderSwan (upright)", 144, 224, 2),
    "psp": ("PSP", 480, 272, 1),
}

# shell, shell edge, glass, pad, buttons
COLORS = {
    "gb": ("#c9c6bf", "#a19e97", "#626673", "#26272b", "#8e2352"),
    "gbc": ("#6b4fa0", "#4a3478", "#17171c", "#1d1d22", "#2a2a31"),
    "gba": ("#5a53a3", "#3d3780", "#15151b", "#c9c9d4", "#c9c9d4"),
    "gamegear": ("#26272b", "#121316", "#0e0e12", "#3a3c42", "#3a3c42"),
    "ngpc": ("#b9bec6", "#878d97", "#1b1c22", "#2b2d33", "#2b2d33"),
    "wonderswan": ("#d5dbe3", "#a3acb8", "#22252c", "#7d8794", "#7d8794"),
    "wonderswan-up": ("#d5dbe3", "#a3acb8", "#22252c", "#7d8794", "#7d8794"),
    "psp": ("#1a1b20", "#08080a", "#08080b", "#34363e", "#34363e"),
}


def rgb(c: str) -> tuple[int, int, int]:
    return tuple(int(c[i:i + 2], 16) for i in (1, 3, 5))


def mix(a: str, b: str, t: float) -> tuple[int, int, int]:
    return tuple(round(x + (y - x) * t) for x, y in zip(rgb(a), rgb(b)))


class Canvas:
    def __init__(self, top: str, bottom: str):
        self.im = Image.new("RGB", (W * S, H * S))
        d = ImageDraw.Draw(self.im)
        for y in range(H * S):
            d.line([(0, y), (W * S, y)], fill=mix(top, bottom, y / (H * S)))

    def paint(self, shape, color, blur=0.0, offset=(0, 0), alpha=1.0):
        """`shape(draw)` fills a mask; the color goes through it (blurred = a shadow or a light)."""
        mask = Image.new("L", self.im.size)
        shape(ImageDraw.Draw(mask))
        if offset != (0, 0):
            mask = ImageChops.offset(mask, round(offset[0] * S), round(offset[1] * S))
        if blur:
            mask = mask.filter(ImageFilter.GaussianBlur(blur * S))
        if alpha < 1:
            mask = mask.point(lambda v: round(v * alpha))
        self.im.paste(Image.new("RGB", self.im.size, color), mask=mask)

    def raised(self, shape, color, depth=2.0):
        """A part above the shell: shadow below, light on the upper edge."""
        self.paint(shape, "#000000", blur=depth * 1.6, offset=(0, depth * 1.5), alpha=0.55)
        self.paint(shape, mix(color, "#ffffff", 0.35), offset=(0, -depth * 0.45))
        self.paint(shape, color)

    def sunk(self, shape, color, shell):
        """The glass of the screen: light under it, dark above."""
        self.paint(shape, mix(shell, "#ffffff", 0.5), offset=(0, 1.4))
        self.paint(shape, mix(shell, "#000000", 0.45), offset=(0, -1.4))
        self.paint(shape, color)


def rrect(x0, y0, x1, y1, r):
    return lambda d: d.rounded_rectangle([x0 * S, y0 * S, x1 * S, y1 * S], r * S, fill=255)


def disc(cx, cy, r):
    return lambda d: d.ellipse([(cx - r) * S, (cy - r) * S, (cx + r) * S, (cy + r) * S], fill=255)


def cross(cx, cy, r, arm):
    def draw(d):
        rrect(cx - r, cy - arm, cx + r, cy + arm, 3)(d)
        rrect(cx - arm, cy - r, cx + arm, cy + r, 3)(d)
    return draw


def game_rect(sid: str, variant: str) -> tuple[int, int, int, int]:
    _, w, h, n = SCREENS[sid]
    if variant == "b":
        gw, gh = w * n, h * n
    else:
        k = min(W / w, H / h)
        gw, gh = round(w * k), round(h * k)
    x, y = (W - gw) // 2, (H - gh) // 2
    return x, y, x + gw, y + gh


def pad(c, sid, cx, cy, r, colors):
    c.sunk(disc(cx, cy, r + 6), mix(colors[0], "#000000", 0.12), colors[0])
    if sid.startswith("ngp"):
        c.raised(disc(cx, cy, r - 2), colors[3], 3)
        c.paint(disc(cx, cy, r * 0.55), mix(colors[3], "#ffffff", 0.12))
        return
    c.raised(cross(cx, cy, r, r * 0.34), colors[3], 2.2)
    c.paint(disc(cx, cy, r * 0.2), mix(colors[3], "#000000", 0.25))


def four(c, cx, cy, step, r, color):
    for dx, dy in ((0, -1), (1, 0), (0, 1), (-1, 0)):
        c.raised(disc(cx + dx * step, cy + dy * step, r), color, 1.8)


def border(sid: str, variant: str) -> Image.Image:
    colors = shell, edge, glass, pad_color, button = COLORS[sid]
    x0, y0, x1, y1 = game_rect(sid, variant)
    left, top = x0, y0
    c = Canvas(mix_hex(shell, "#ffffff", 0.10), mix_hex(shell, edge, 0.55))
    # the rounded body on the dark corners of the screen
    if variant == "b":
        inv = Image.new("L", c.im.size, 255)
        ImageDraw.Draw(inv).rounded_rectangle([2 * S, 2 * S, (W - 2) * S, (H - 2) * S], 26 * S, fill=0)
        c.im.paste(Image.new("RGB", c.im.size, "#000000"), mask=inv)
        c.paint(lambda d: d.rounded_rectangle([3 * S, 3 * S, (W - 3) * S, (H - 3) * S], 25 * S, outline=255, width=3 * S // 2),
                mix(shell, "#ffffff", 0.45), blur=0.5, alpha=0.8)
    # the glass around the game: as wide as the free side allows, the controls keep their room
    controls = left >= 70 and sid not in ("gb", "gbc", "wonderswan-up")
    gx = 10 if controls else (max(8, left - 20) if left >= 30 else left)
    gy = max(6, min(top - 8, 20)) if top >= 16 else top
    c.sunk(rrect(x0 - gx, y0 - gy, x1 + gx, y1 + gy, 12 if top else 0), glass, shell)
    mid = H / 2
    if controls:
        cx, rx = left / 2 - 3, W - left / 2 + 3
        if sid == "wonderswan":
            four(c, cx, mid - 62, 20, 9.5, pad_color)
            four(c, cx, mid + 48, 20, 9.5, pad_color)
            c.raised(disc(rx + 12, mid + 28, 14), button)
            c.raised(disc(rx - 12, mid + 58, 14), button)
        else:
            pad(c, sid, cx, mid - (30 if sid != "gamegear" else 10), 26, colors)
            if sid == "psp":
                four(c, rx, mid - 30, 21, 10.5, button)
                c.raised(disc(cx, mid + 52, 17), "#4a4c55", 2.6)
            else:
                c.raised(disc(rx + 14, mid - 36, 15), button)
                c.raised(disc(rx - 14, mid - 8, 15), button)
        if top >= 60:
            # shoulders and speaker slots, where the body shows above and below
            for sx in (22, W - 132):
                c.raised(rrect(sx, 8, sx + 110, 24, 8), mix_hex(shell, "#ffffff", 0.18), 1.6)
            for i in range(6):
                c.sunk(rrect(W - 128 + i * 15, H - 46, W - 122 + i * 15, H - 20, 3), mix(shell, "#000000", 0.6), shell)
            for i in range(2):
                c.raised(rrect(42 + i * 44, H - 40, 74 + i * 44, H - 28, 6), mix_hex(shell, "#000000", 0.35), 1.4)
    if sid in ("gb", "gbc") and left >= 40:
        led = x0 - gx / 2
        c.paint(disc(led, 176, 9), "#ff2a2a", blur=5, alpha=0.5)
        c.paint(disc(led, 176, 4.2), "#ff4a3d")
        if sid == "gb":
            for i, col in enumerate(("#8e2352", "#2c3a7c")):
                for a, b in ((x0 - gx + 8, x0 - 8), (x1 + 8, x1 + gx - 8)):
                    c.paint(rrect(a, 30 + i * 8, b, 33 + i * 8, 1), col)
    if sid == "wonderswan-up" and left >= 100:
        four(c, left / 2, 120, 27, 13, pad_color)
        four(c, left / 2, 330, 27, 13, pad_color)
        c.raised(disc(W - left / 2 + 20, 300, 18), button)
        c.raised(disc(W - left / 2 - 20, 345, 18), button)
        for i in range(6):
            c.sunk(rrect(W - left / 2 - 40, 90 + i * 14, W - left / 2 + 40, 95 + i * 14, 2.5), mix(shell, "#000000", 0.6), shell)
    # a thin dark step into the picture
    c.paint(rrect(x0 - 2, y0 - 2, x1 + 2, y1 + 2, 2), "#000000")
    return c.im.resize((W, H), Image.LANCZOS)


def mix_hex(a: str, b: str, t: float) -> str:
    return "#%02x%02x%02x" % mix(a, b, t)


def scene(sid: str) -> Image.Image:
    """A made-up game picture in the pixels of the handheld."""
    _, w, h, _ = SCREENS[sid]
    p = (["#e3f0c0", "#a9c46c", "#5f8a3c", "#23401f"] if sid == "gb"
         else ["#8fd3ff", "#ffffff", "#3aa655", "#7a4a24"])
    im = Image.new("RGB", (w, h), p[0])
    d = ImageDraw.Draw(im)
    for cx, cy in ((w // 5, h // 5), (w * 3 // 4, h // 7)):
        for dx in (-8, 0, 8):
            d.ellipse([cx + dx - 7, cy - 5, cx + dx + 7, cy + 5], fill=p[1])
    ground = h - h // 5
    d.rectangle([0, ground, w, h], fill=p[3])
    d.rectangle([0, ground, w, ground + 4], fill=p[2])
    for x in range(0, w, 16):
        d.rectangle([x, ground + 8, x + 6, ground + 11], fill=p[2])
    for i in range(4):
        d.rectangle([w // 2 + i * 12, ground - 44, w // 2 + i * 12 + 10, ground - 34], fill=p[3], outline=p[1])
    d.rectangle([w // 4, ground - 16, w // 4 + 10, ground - 1], fill=p[3])
    d.rectangle([w // 4 + 2, ground - 22, w // 4 + 9, ground - 15], fill=p[1], outline=p[3])
    return im


def screen(sid: str, variant: str) -> Image.Image:
    im = border(sid, variant)
    x0, y0, x1, y1 = game_rect(sid, variant)
    im.paste(scene(sid).resize((x1 - x0, y1 - y0), Image.NEAREST), (x0, y0))
    return im


def main(out: Path) -> None:
    out.mkdir(parents=True, exist_ok=True)
    sheet = Image.new("RGB", (4 * 330 + 10, 4 * 270 + 10), "#30343c")
    d = ImageDraw.Draw(sheet)
    for i, sid in enumerate(SCREENS):
        for j, variant in enumerate("ab"):
            im = screen(sid, variant)
            im.save(out / f"{sid}-{variant}.png")
            x, y = 10 + (i % 2 * 2 + j) * 330, 28 + i // 2 * 270
            sheet.paste(im.resize((320, 240), Image.LANCZOS), (x, y))
            d.text((x, y - 15), f"{SCREENS[sid][0]}  {variant.upper()}", fill="#ffffff")
    sheet.save(out / "sheet.png")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
