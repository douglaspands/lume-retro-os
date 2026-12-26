"""picture-smoothing 1.2: the exact "Sharp" picture, the wave of the one-pass shader, and the Mali-400's arithmetic.

`exact` is the definition: every panel pixel is the average of the game pixels under it, weighted by
area. `mali_*` repeat the shaders with the number formats of the Mali-400 as far as they are known:

- fragment registers: 16-bit floats (numpy float16), rounded after every operation;
- a varying used as it is in a lookup: ASSUMED 24-bit float, 16-bit fraction (not measured here);
- bilinear weights: ASSUMED 8 bits, and the filtered color ASSUMED rounded to 8 bits (the worst case).

They bound what to expect. The proof is the capture of the console (task 3.2).
"""

import re
import struct
import zlib
from pathlib import Path

import numpy as np

REPO = Path(__file__).resolve().parents[2]
SHADERS = REPO / "aports/lume-retroarch-cfg/files/usr/share/lume/shaders"
ONE_PASS = SHADERS / "lume-sharp.glslp"
TWO_PASS = SHADERS / "lume-sharp-2pass.glslp"
WAVE = 32


def preset(path):
    """The keys of a .glslp file."""
    return dict(re.findall(r'^(\w+)\s*=\s*"([^"]*)"', Path(path).read_text(), re.M))


# --- the wave --------------------------------------------------------------------------------

def wave_row():
    """Distance to the middle of the nearest even game pixel, and the side of the odd one."""
    k = np.arange(WAVE)
    distance = 8 + 15 * np.minimum(k, WAVE - k)
    side = np.where(k % (WAVE // 2) == 0, 128, np.where(k < WAVE // 2, 255, 0))
    return distance, side


def wave_pixels():
    distance, side = wave_row()
    px = np.empty((WAVE, WAVE, 4), np.uint8)
    px[..., 0], px[..., 2] = distance[None, :], side[None, :]
    px[..., 1], px[..., 3] = distance[:, None], side[:, None]
    return px


def write_png(path, px):
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    rows = b"".join(b"\0" + row.tobytes() for row in px)
    head = struct.pack(">IIBBBBB", px.shape[1], px.shape[0], 8, 6, 0, 0, 0)
    Path(path).write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(rows, 9))
                           + chunk(b"IEND", b""))


def read_png(path):
    """An 8-bit RGBA PNG without row filters, as write_png makes it."""
    data, pos, idat, size = Path(path).read_bytes(), 8, b"", None
    while pos < len(data):
        length, kind = struct.unpack(">I4s", data[pos:pos + 8])
        body = data[pos + 8:pos + 8 + length]
        if kind == b"IHDR":
            size = struct.unpack(">IIBBBBB", body)
        elif kind == b"IDAT":
            idat += body
        pos += 12 + length
    if size is None or size[2:] != (8, 6, 0, 0, 0):
        raise ValueError(f"{path}: not an 8-bit RGBA PNG")
    rows = np.frombuffer(zlib.decompress(idat), np.uint8).reshape(size[1], 1 + 4 * size[0])
    if rows[:, 0].any():
        raise ValueError(f"{path}: filtered rows")
    return rows[:, 1:].reshape(size[1], size[0], 4)


# --- the exact pictures ----------------------------------------------------------------------

def positions(n_in, n_out):
    return (np.arange(n_out) + 0.5) * n_in / n_out


def blend(px, columns, rows):
    """px (0-255 floats) through (first, second, weight of the second) of each axis."""
    x0, x1, fx = columns
    y0, y1, fy = rows
    fx, fy = fx[None, :, None], fy[:, None, None]
    top = px[y0][:, x0] * (1 - fx) + px[y0][:, x1] * fx
    low = px[y1][:, x0] * (1 - fx) + px[y1][:, x1] * fx
    return top * (1 - fy) + low * fy


def seam_axis(n_in, n_out, width):
    """The mix around each seam, `width` game pixels wide."""
    pos = positions(n_in, n_out)
    base = np.floor(pos - 0.5)
    f = np.clip((pos - 0.5 - base - 0.5) / width + 0.5, 0, 1)
    return np.clip(base, 0, n_in - 1).astype(int), np.clip(base + 1, 0, n_in - 1).astype(int), f


def exact(px, size):
    """One panel pixel wide mix (the plain bilinear when the picture is larger than the panel)."""
    return blend(px, *(seam_axis(n, m, min(n / m, 1.0)) for n, m in ((px.shape[1], size[0]), (px.shape[0], size[1]))))


def doubled(px, size):
    """What the two-pass form is meant to give: half a game pixel wide mix."""
    return blend(px, *(seam_axis(n, m, 0.5) for n, m in ((px.shape[1], size[0]), (px.shape[0], size[1]))))


# --- the Mali-400 ----------------------------------------------------------------------------

def f16(v):
    return np.asarray(v, np.float64).astype(np.float16).astype(np.float64)


def f24(v):
    m, e = np.frexp(np.asarray(v, np.float64))
    return np.ldexp(np.rint(m * 2 ** 17) / 2 ** 17, e)


def mix16(a, b, w):
    return f16(f16(a * f16(1 - w)) + f16(b * w))


def _lookup(px, columns, rows):
    return f16(px[rows][:, columns] / 255)


def _byte(v):
    return np.rint(np.clip(v, 0, 1) * 255)


def mali_one_pass(px, size, texture, straight=True):
    """lume-sharp.glsl. straight=False: the wave's coordinate goes through a 16-bit register too, what
    a change of the varyings would cause."""
    first, second, weights = [], [], []
    for n, m in ((px.shape[1], size[0]), (px.shape[0], size[1])):
        pos, scale = positions(n, m), max(m / n, 1.0)
        at = (f24 if straight else f16)(0.5 * (pos - 0.5) + 0.5 / WAVE - n // 4) * WAVE - 0.5
        i = np.floor(at).astype(int)
        part = np.floor((at - i) * 256) / 256
        distance, side = (f16(np.rint(row[i % WAVE] * (1 - part) + row[(i + 1) % WAVE] * part) / 255)
                          for row in wave_row())
        step = f16(f16(side - 0.5) * f16(2 / texture))
        for far, found in ((0.0, first), (1.0, second)):
            texel = np.floor(f16(f16(pos / texture) + f16(f16(far - distance) * step)) * texture)
            found.append(np.clip(texel, 0, texture - 1).astype(int))
        slope = scale * (1 + (abs(scale - round(scale)) <= 1 / 256) * 3 / 512)
        weights.append(np.clip(f16(f16(distance * f16(slope * 255 / 240)) + f16(0.5 - slope * (0.5 + 8 / 240))),
                               0, 1))
    whole = np.zeros((texture, texture, 3))
    whole[..., 0] = whole[..., 2] = 255  # magenta outside the picture, as in render.c
    whole[:px.shape[0], :px.shape[1]] = px
    wx, wy = weights[0][None, :, None], weights[1][:, None, None]
    top = mix16(_lookup(whole, first[0], first[1]), _lookup(whole, second[0], first[1]), wx)
    low = mix16(_lookup(whole, first[0], second[1]), _lookup(whole, second[0], second[1]), wx)
    return _byte(mix16(top, low, wy))


def mali_position_in_shader(px, size, texture):
    """The usual one-pass shader, that computes the position in the fragment shader: for comparison."""
    axes = []
    for n, m in ((px.shape[1], size[0]), (px.shape[0], size[1])):
        pos = f16(f16(positions(n, m) / texture) * texture)
        base = np.floor(f16(pos - 0.5))
        f = np.clip(f16(f16(f16(f16(pos - 0.5) - base) - 0.5) * f16(m / n)) + 0.5, 0, 1)
        # the bilinear lookup at the computed position, itself a 16-bit number
        at = f16(f16(base + 0.5 + f) / texture) * texture - 0.5
        base = np.floor(at)
        axes.append((np.clip(base, 0, n - 1).astype(int), np.clip(base + 1, 0, n - 1).astype(int), at - base))
    return np.rint(blend(px, *axes))


def mali_two_pass(px, size, texture):
    axes, parts = [], []
    for n, m in ((px.shape[1], size[0]), (px.shape[0], size[1])):
        at = f24(positions(n, m) / texture) * texture * 2 - 0.5
        base = np.floor(at)
        part = np.floor((at - base) * 256) / 256
        full = n == texture  # no black row beside the picture
        one, two = np.clip(base, 0, None).astype(int), np.clip(base + 1, 0, 2 * n - full).astype(int)
        axes.append((one, two, part))
        parts.append(np.clip(f16(2 * n + 0.5 - 2 * positions(n, m) + full), 0, 1))
    whole = np.zeros((2 * px.shape[0] + 1, 2 * px.shape[1] + 1, 3))
    whole[:-1, :-1] = px.repeat(2, 0).repeat(2, 1)
    color = f16(np.rint(blend(whole, *axes)) / 255)
    share = f16(parts[0][None, :, None] * parts[1][:, None, None])
    return _byte(f16(color * f16(1 / share)))


if __name__ == "__main__":
    write_png(SHADERS / "lume-sharp-wave.png", wave_pixels())
    print(f"wrote {SHADERS / 'lume-sharp-wave.png'}")
