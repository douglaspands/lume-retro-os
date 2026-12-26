"""picture-smoothing 1.2: the "Sharp" presets against the exact picture, and their cost per GPU.

    .venv/bin/python tests/sharp/sharp_test.py [--out cache/tmp/sharp] [--stages render,fp16,gpu]

render  draws generated pictures through the real presets (render.c, Mesa's software renderer in the
        shader-db image) and compares them with the exact picture of model.py
fp16    the same with the arithmetic of the Mali-400 emulated (model.py says what is assumed)
gpu     compiles the shaders with the project's Mesa for both GPUs (docs/gpu/shaderdb.md; the PC Mesa
        of `lume gpu shaderdb --build-only` must be in the cache) and prints the instruction counts

No console and no game: every picture is generated. The exit status is 0 only when all pass.
"""

import argparse
import re
import subprocess
import sys
from pathlib import Path

import numpy as np

REPO = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(REPO), str(REPO / "src")]

from lume_tool import gpu_shaderdb  # noqa: E402
from tests.sharp import model  # noqa: E402

# name, picture, texture side (RetroArch: the core's largest side, up to a power of two), viewport,
# quarter turns
CASES = [
    ("cps", (384, 224), 512, (640, 480), 0),
    ("snes", (256, 224), 512, (640, 480), 0),
    ("snes-tight", (256, 224), 256, (640, 480), 0),
    ("gba", (240, 160), 256, (640, 427), 0),
    ("wonderswan", (224, 144), 256, (640, 411), 0),
    ("megadrive", (320, 224), 512, (640, 480), 0),
    ("ps1-2x", (320, 240), 1024, (640, 480), 0),
    ("wide-512", (512, 240), 512, (640, 480), 0),
    ("one-to-one", (640, 480), 1024, (640, 480), 0),
    ("three-times", (208, 160), 256, (624, 480), 0),
    ("four-times", (160, 120), 256, (640, 480), 0),
    ("gb", (160, 144), 256, (533, 480), 0),
    ("window-2x", (256, 224), 512, (512, 448), 0),
    ("larger", (720, 480), 1024, (640, 480), 0),
    ("vertical", (384, 224), 512, (360, 480), 1),
    ("vertical-back", (384, 224), 512, (360, 480), 3),
    ("upside-down", (320, 224), 512, (640, 480), 2),
    ("portrait", (224, 144), 256, (308, 480), 1),
]
PANEL = (640, 480)
INTEGER = {"ps1-2x", "one-to-one", "three-times", "four-times", "window-2x"}
TABLE = {"cps", "snes", "snes-tight", "gba", "wonderswan", "megadrive", "ps1-2x"}
LIMIT = 2
STRAIGHT = re.compile(r"load\.v \^discard\.xy \d+\.xy, texld")
failures = 0


def check(good, text):
    global failures
    failures += not good
    print(f"{'ok  ' if good else 'FAIL'} {text}", flush=True)


def pictures(w, h):
    """Black and white dots (the hardest), color noise and a ramp framed in white."""
    y, x = np.mgrid[:h, :w]
    dots = np.repeat((((x + y) % 2) * 255)[..., None], 3, 2)
    noise = np.random.default_rng(w * 1000 + h).integers(0, 256, (h, w, 3))
    ramp = np.stack([x * 255 // w, y * 255 // h, (x + y) % 256], 2)
    ramp[[0, -1]] = 255
    ramp[:, [0, -1]] = 255
    return {"dots": dots.astype(np.uint8), "noise": noise.astype(np.uint8), "ramp": ramp.astype(np.uint8)}


def size_of(view, turns):
    return view[::-1] if turns % 2 else view


def script_of(preset_path):
    """The passes of a preset as script lines (a filter left to video_smooth is a KeyError)."""
    keys = model.preset(preset_path)
    lines = []
    if "textures" in keys:
        name = keys["textures"]
        assert keys[f"{name}_wrap_mode"] == "repeat"
        lines.append(f"lut {name} /out/wave.raw {model.WAVE} {model.WAVE} {int(keys[f'{name}_linear'] == 'true')}")
    for i in range(int(keys["shaders"])):
        scale = int(float(keys.get(f"scale{i}", "0")))
        lines.append(f"pass /shaders/{keys[f'shader{i}']} {int(keys[f'filter_linear{i}'] == 'true')} {scale}")
    return lines


def container(tag, volumes, script):
    command = ["nice", "podman", "run", "--rm", "--network=none"]
    for host, guest in volumes.items():
        command += ["-v", f"{host}:{guest}:z"]
    return subprocess.run(command + [tag, "sh", "-c", script], text=True, capture_output=True)


def shaderdb_image():
    return gpu_shaderdb.image_tag(gpu_shaderdb.CONTAINERFILE.read_text(), gpu_shaderdb.image_build_args())


def rows(errors):
    return f"largest {max(e.max() for e in errors):5.1f}, mean {np.mean([e.mean() for e in errors]):6.3f}"


def render(out):
    (out / "wave.raw").write_bytes(model.read_png(model.SHADERS / "lume-sharp-wave.png").tobytes())
    lines, jobs = [], []
    for name, (w, h), texture, view, turns in CASES:
        left, low = (PANEL[0] - view[0]) // 2, (PANEL[1] - view[1]) // 2
        for kind, px in pictures(w, h).items():
            raw = out / f"{name}-{kind}.raw"
            raw.write_bytes(np.dstack([px, np.full((h, w), 255, np.uint8)]).tobytes())
            for depth in ("8888", "565"):
                for form, passes in (("plain", ["pass /shaders/lume-sharp-2pass-double.glsl 0 0"]),
                                     ("one", script_of(model.ONE_PASS)), ("two", script_of(model.TWO_PASS))):
                    result = out / f"{name}-{kind}-{depth}-{form}.out"
                    result.unlink(missing_ok=True)
                    lines += [f"picture /out/{raw.name} {w} {h} {texture} {depth}",
                              f"panel {PANEL[0]} {PANEL[1]} {left} {low} {view[0]} {view[1]} {turns}",
                              *passes, f"render /out/{result.name}"]
                    jobs.append((name, kind, depth, form, px, result))
    (out / "script").write_text("\n".join(lines) + "\n")
    done = container(shaderdb_image(), {out: "/out", model.SHADERS: "/shaders", REPO / "tests/sharp": "/test"},
                     "cc -O2 -Wall -o /tmp/render /test/render.c -lEGL -lm && LIBGL_ALWAYS_SOFTWARE=1 "
                     "/tmp/render /out/script")
    print((done.stdout + done.stderr).strip())
    if done.returncode:
        check(False, "the presets draw")
        return
    cases = {c[0]: c for c in CASES}
    errors = {}
    for name, kind, depth, form, px, result in jobs:
        _, _, _, view, turns = cases[name]
        got = np.frombuffer(result.read_bytes(), np.uint8).reshape(PANEL[1], PANEL[0], 4)[..., :3].astype(float)
        source = px.astype(float)
        if depth == "565":
            r, g, b = px[..., 0] >> 3, px[..., 1] >> 2, px[..., 2] >> 3
            source = np.stack([r / 31, g / 63, b / 31], 2) * 255
        left, top = (PANEL[0] - view[0]) // 2, PANEL[1] - (PANEL[1] - view[1]) // 2 - view[1]
        window = got[top:top + view[1], left:left + view[0]]
        outside = got.sum() - window.sum()
        size = size_of(view, turns)
        if form == "plain":  # drawn without a filter: what Off shows
            plain = window
            continue
        errors.setdefault((name, form, "plain"), []).append(np.abs(window - plain))
        for what, picture in (("exact", model.exact(source, size)), ("doubled", model.doubled(source, size))):
            error = np.abs(window - np.rot90(np.rint(picture), turns))
            errors.setdefault((name, form, what), []).append(error)
        errors.setdefault((name, form, "outside"), []).append(np.array([outside]))
    for name in cases:
        one = errors[name, "one", "exact"]
        # the rounding of the wave to 8 bits grows with the scale: one level more above 3x
        size = size_of(cases[name][3], cases[name][4])
        limit = LIMIT + (max(size[0] / cases[name][1][0], size[1] / cases[name][1][1]) > 3)
        check(max(e.max() for e in one) <= limit, f"one pass, {name}: against the exact picture: {rows(one)}")
        two = errors[name, "two", "doubled"]
        check(max(e.max() for e in two) <= LIMIT, f"two passes, {name}: against its own maths: {rows(two)}; "
              f"against the exact picture: {rows(errors[name, 'two', 'exact'])}")
        if name in INTEGER:
            same = max(e.max() for e in errors[name, "one", "plain"]) == 0
            check(same, f"one pass, {name}: equal to the plain picture")
        if name in ("ps1-2x", "window-2x", "one-to-one"):
            same = max(e.max() for e in errors[name, "two", "plain"]) == 0
            check(same, f"two passes, {name}: equal to the plain picture")
        clean = all(e.max() == 0 for form in ("one", "two") for e in errors[name, form, "outside"])
        check(clean, f"both forms, {name}: black outside the picture")


def fp16():
    """`usual`: the common shader, that computes the position; `packed`: the one-pass form if its wave
    were read through a 16-bit register."""
    print("16-bit floats, against the exact picture")
    for name, (w, h), texture, view, turns in CASES:
        size = size_of(view, turns)
        found = {"one": [], "usual": [], "packed": [], "two": [], "own": []}
        for px in pictures(w, h).values():
            px = px.astype(float)
            right = np.rint(model.exact(px, size))
            two = model.mali_two_pass(px, size, texture)
            found["one"].append(np.abs(model.mali_one_pass(px, size, texture) - right))
            found["usual"].append(np.abs(model.mali_position_in_shader(px, size, texture) - right))
            found["packed"].append(np.abs(model.mali_one_pass(px, size, texture, straight=False) - right))
            found["two"].append(np.abs(two - right))
            found["own"].append(np.abs(two - np.rint(model.doubled(px, size))))
        text = (f"{name}: one pass {rows(found['one'])} | packed {rows(found['packed'])} | usual "
                f"{rows(found['usual'])} | two passes {rows(found['two'])} (own maths: {rows(found['own'])})")
        if name in TABLE:
            check(max(e.max() for e in found["one"]) <= LIMIT, text)
        else:
            print(f"     {text}")


def gpu(out):
    from lume_tool.glibc_base import mesa_source
    from lume_tool.paths import _main_repo_root

    tag, mesa = shaderdb_image(), mesa_source()
    key = gpu_shaderdb.mesa_key(mesa, tag)
    folder = _main_repo_root(REPO) / ".cache/lume-gpu/shaderdb-mesa" / key
    if not (folder / gpu_shaderdb.MARKER).is_file():
        check(False, f"no PC Mesa of the build {key}: run `lume gpu shaderdb --console ga36 --build-only`")
        return
    tests = out / "shaders"
    tests.mkdir(exist_ok=True)
    names = ["lume-sharp", "lume-sharp-2pass-double", "lume-sharp-2pass-scale"]
    for name in names:
        source = (model.SHADERS / f"{name}.glsl").read_text()
        (tests / f"{name}.shader_test").write_text(
            "[require]\nGLSL ES >= 1.00\n\n[vertex shader]\n#version 100\n#define VERTEX\n" + source
            + "\n[fragment shader]\n#version 100\n#define FRAGMENT\n" + source)
    for console, one in gpu_shaderdb.GPUS.items():
        (out / "run.txt").unlink(missing_ok=True)
        container(tag, {out: "/out", folder: gpu_shaderdb.MESA_PREFIX},
                  gpu_shaderdb.run_script(one, "/out/shaders", 1))
        entries = gpu_shaderdb.parse_run_output((out / "run.txt").read_text())
        for name in names:
            stages = {e.stage: e.stats for e in entries if Path(e.source).stem == name}
            check("fragment" in stages, f"{console} ({one.gpu}, Mesa {mesa.version}) {name}: compiles")
            for stage, stats in stages.items():
                print(f"       {stage}: " + ", ".join(f"{v} {k}" for k, v in stats.items()))
    straight_lookups(out, tag, folder, names)


def straight_lookups(out, tag, folder, names):
    """Each shader has one lookup whose coordinate goes from the varying to the texture unit, without
    a 16-bit register between them (lima's own listing of the machine code)."""
    for name in names:
        listing = container(tag, {out: "/out", folder: gpu_shaderdb.MESA_PREFIX},
                            "LIMA_DEBUG=pp " + gpu_shaderdb.run_script(
                                gpu_shaderdb.GPUS["ga36"], f"/out/shaders/{name}.shader_test", 1).replace(
                                    "export ", "export LIMA_DEBUG=pp ", 1))
        text = (out / "run.txt").read_text() + listing.stderr
        check(len(STRAIGHT.findall(text)) == 1, f"ga36 {name}: one lookup straight from the varying")


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--out", type=Path, default=REPO / "cache/tmp/sharp")
    parser.add_argument("--stages", default="render,fp16,gpu")
    args = parser.parse_args()
    args.out = args.out.resolve()
    args.out.mkdir(parents=True, exist_ok=True)
    stages = args.stages.split(",")
    if "render" in stages:
        render(args.out)
    if "fp16" in stages:
        fp16()
    if "gpu" in stages:
        gpu(args.out)
    print(f"{failures} failed" if failures else "all passed")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
