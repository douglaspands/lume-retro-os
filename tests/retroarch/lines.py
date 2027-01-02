"""The dark lines over the picture (patch 0047), in a RetroArch without a screen.

  lines.py run <folder>     inside the container: retroarch-before (the patches up to 0046), retroarch-lines
                            (all of them) and lines_core.so, of build.sh
  lines.py check <folder>   compares; ends with 1 when something is not as expected. Pictures in <folder>/shots

Needs numpy for the check.
"""
import os
import shutil
import subprocess
import sys
from pathlib import Path

ART = Path(__file__).resolve().parents[2] / "aports/lume-games/files/usr/share/lume/borders"
CONFIG = """\
video_driver = "gl"
video_context_driver = "kms"
video_threaded = "true"
video_vsync = "true"
video_font_enable = "true"
video_smooth = "false"
video_allow_rotate = "true"
aspect_ratio_index = "22"
auto_shaders_enable = "false"
menu_driver = "rgui"
menu_enable_widgets = "false"
audio_driver = "null"
audio_enable = "false"
input_driver = "null"
input_joypad_driver = "null"
config_save_on_exit = "false"
threaded_data_runloop_enable = "false"
pause_nonactive = "false"
menu_pause_libretro = "false"
menu_timedate_enable = "false"
"""
TABLE = ("snes:256x224:0:1.3333,md:320x224:0:1.3333,psx:320x240:0:1.3333,cps:384x224:0:1.3333,hires:512x224:0:1.3333,"
         "flip:256x224:0:1.3333,tall:640x480:0:1.3333,side:320x192:1:0.75,again:320x240:0:1.3333,"
         "menu:320x240:0:1.3333")
HANDHELD = "gb:160x144:0:1.1111,gba:240x160:0:1.5,ws:224x144:0:1.5556,up:224x144:1:0.6429,menu:160x144:0:1.1111"
DOOM = "doom:640x400:0:1.3333"
# name: (steps, lume_lines or None for no key at all, border)
CASES = {"table-none": (TABLE, None, False), "table-off": (TABLE, "", False), "table-wrong": (TABLE, "columns", False),
         "table-rows": (TABLE, "rows", False), "table-cols": (TABLE, "cols", False), "table-grid": (TABLE, "grid", False),
         "doom-off": (DOOM, "", False), "doom-rows": (DOOM, "rows", False),
         "hand-none": (HANDHELD, None, False), "hand-off": (HANDHELD, "", False), "hand-grid": (HANDHELD, "grid", False),
         "hand-rows": (HANDHELD, "rows", False), "hand-cols": (HANDHELD, "cols", False),
         "hand-border": (HANDHELD, None, True), "hand-both": (HANDHELD, "grid", True)}


LOSS = 1 - (1 - 0.1875) ** 2.2   # LUME_LINES_DARK


def run(folder):
    (folder / "home").mkdir(exist_ok=True)
    shutil.copy(ART / "gb.png", folder / "border.png")
    shutil.copy(ART / "wonderswan-up.png", folder / "border-up.png")
    for version in ("before", "lines"):
        for case, (steps, lines, border) in CASES.items():
            shots = folder / "shots" / f"{version}-{case}"
            shots.mkdir(parents=True, exist_ok=True)
            cfg = folder / f"{version}-{case}.cfg"
            cfg.write_text(CONFIG + (f'lume_lines = "{lines}"\n' if lines is not None else "")
                           + (f'lume_border = "{folder}/border"\n' if border else ""))
            env = dict(os.environ, HOME=str(folder / "home"), EGL_PLATFORM="surfaceless", LIBGL_ALWAYS_SOFTWARE="1",
                       GALLIUM_DRIVER="llvmpipe", RA_TEST_LOG=str(folder / f"{version}-{case}.log"),
                       RA_TEST_STEPS=steps, RA_TEST_SHOTS=str(shots), RA_TEST_CORE="PrBoom" if steps == DOOM else "lines test")
            r = subprocess.run([folder / f"retroarch-{version}", "-v", "-c", cfg, "-L", folder / "lines_core.so"],
                               env=env, capture_output=True, text=True, timeout=120)
            (folder / f"{version}-{case}.txt").write_text(r.stdout + r.stderr)
            print(version, case, "exit", r.returncode, *[x for x in r.stderr.splitlines() if x.startswith("TEST:")], flush=True)


def check(folder):
    import numpy as np
    bad = []

    def expect(ok, text):
        print("ok  " if ok else "FAIL", text)
        if not ok:
            bad.append(text)

    def log(version, case):
        return [x.split() for x in (folder / f"{version}-{case}.log").read_text().splitlines() if x[0] != "#"]

    def shot(version, case, name):
        raw = (folder / "shots" / f"{version}-{case}" / f"{name}.ppm").read_bytes()
        return np.frombuffer(raw[-640 * 480 * 3:], np.uint8).reshape(480, 640, 3).astype(float)

    def light(a):
        return (a / 255) ** 2.2

    # off: the same pictures, and the same textures made, as without the patch
    for old, new in (("table-none", "table-none"), ("table-none", "table-off"), ("table-none", "table-wrong"),
                     ("hand-none", "hand-off"), ("hand-border", "hand-border")):
        a, b = log("before", old), log("lines", new)
        expect(len(a) > 50 and [x[1:] for x in a] == [x[1:] for x in b], f"{new}: {len(a)} pictures as without the patch")

    for name, rows in (("snes", 224), ("md", 224), ("psx", 240), ("cps", 224), ("hires", 224), ("again", 240), ("side", 192), ("doom", 200)):
        case = "doom" if name == "doom" else "table"
        off, on = shot("lines", f"{case}-off", name), shot("lines", f"{case}-rows", name)
        if name == "side":   # upright: the rows of the game go down the screen
            off, on = off[:, 140:500].transpose(1, 0, 2), on[:, 140:500].transpose(1, 0, 2)
        px = off.shape[0]
        # by the part of the light that stays, where the picture is not dark
        dark = np.array([1 - light(on[y])[off[y] > 60].mean() / light(off[y])[off[y] > 60].mean() for y in range(px)])
        cell = (2 * np.arange(px) + 1) * rows // (2 * px)
        lost = np.array([dark[cell == r].mean() for r in range(rows)])
        last = np.array([dark[cell == r][-1] for r in range(rows)])
        expect(lost.std() < 0.012 and abs(lost.mean() - LOSS * rows / px) < 0.01 and last.min() > 0.5 * last.max() > 0.15,
               f"{name}: {rows} lines, each row loses {lost.mean():.3f} of its light (from {lost.min():.3f} to {lost.max():.3f})")
    for name, cols in (("snes", 256), ("md", 320)):
        off, on = shot("lines", "table-off", name), shot("lines", "table-cols", name)
        dark = 1 - light(on[330:]).sum((0, 2)) / light(off[330:]).sum((0, 2))
        cell = (2 * np.arange(640) + 1) * cols // 1280
        lost = np.array([dark[cell == c].mean() for c in range(cols)])
        expect(lost.std() < 0.012 and abs(lost.mean() - LOSS * cols / 640) < 0.01, f"{name}: {cols} columns, each loses {lost.mean():.3f}")
    for name in ("tall", "menu"):
        expect((shot("lines", "table-off", name) == shot("lines", "table-rows", name)).all(), f"{name}: nothing drawn")
    flip = [x for x in log("lines", "table-rows")][5 * 12:6 * 12]
    expect(sum(int(x[4].split("=")[1]) for x in flip) <= sum(int(x[4].split("=")[1]) for x in log("lines", "table-off")[5 * 12:6 * 12]),
           "flip: a size that changes at each frame makes no lines")
    a, b = ([int(x[4].split("=")[1]) for x in log("lines", c)] for c in ("table-off", "table-rows"))
    print(f"     textures made in {len(a)} frames: {sum(a)} off, {sum(b)} on")
    expect(sum(b) - sum(a) <= 8, "the lines are made once for each picture, not for each frame")

    for name, (x, y, w, h) in (("gb", (53, 0, 533, 480)), ("gba", (0, 26, 640, 427)), ("ws", (0, 34, 640, 411)),
                               ("up", (165, 0, 309, 480))):
        none, grid, border, both = (shot("lines", f"hand-{c}", name) for c in ("off", "grid", "border", "both"))
        inside = np.zeros((480, 640), bool)
        inside[y + 1:y + h - 1, x + 2:x + w - 2] = True
        outside = np.ones((480, 640), bool)
        outside[max(y - 1, 0):y + h + 1, max(x - 2, 0):x + w + 2] = False
        expect((both[inside] == grid[inside]).all() and (both[outside] == border[outside]).all()
               and (grid[outside] == none[outside]).all() and (border[inside] == none[inside]).all()
               and not (border[outside] == none[outside]).all(), f"{name}: the border and the grid together, each in its place")
    expect((shot("lines", "hand-off", "menu") == shot("lines", "hand-both", "menu")).all(), "menu: no grid and no border over it")
    for case, name in (("table", "snes"), ("table", "md"), ("table", "psx"), ("table", "cps"), ("table", "hires"), ("table", "side"),
                       ("hand", "gb"), ("hand", "gba"), ("hand", "ws"), ("hand", "up")):
        none = shot("lines", f"{case}-off", name)
        seen = none > 60
        print(f"     {name}, part of the light (of the signal) lost:", ", ".join(
            f"{m} {1 - light(a[seen]).sum() / light(none[seen]).sum():.3f} ({1 - a[seen].sum() / none[seen].sum():.3f})"
            for m in ("rows", "cols", "grid") for a in [shot("lines", f"{case}-{m}", name)]))
    return 1 if bad else 0


if __name__ == "__main__":
    where = Path(sys.argv[2]).resolve()
    sys.exit(run(where) if sys.argv[1] == "run" else check(where))
