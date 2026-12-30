"""The pictures RetroArch shows, with and without the patches of the video thread (0038 and 0039).

  run.py run <folder of build.sh>       inside the container: every version and every case
  run.py check <folder of build.sh>     compares; ends with 1 when something is not as expected

0038 must show the same pictures as before, one by one, with fewer uploads. 0039 must do that too when
nothing is dropped, and show the dropped picture when one is. Two versions broken on purpose must be caught.
"""
import json
import os
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
VERSIONS = ("before", "0038", "0039", "broken-command", "broken-size")
CASES = {"list": {}, "list-16bit": {"RA_TEST_16BIT": "1"}, "drop": {}, "player": {}}
VERTEX = """\
#if defined(VERTEX)
attribute vec4 VertexCoord; attribute vec4 TexCoord; uniform mat4 MVPMatrix; varying vec2 uv;
void main() { gl_Position = MVPMatrix * VertexCoord; uv = TexCoord.xy; }
#elif defined(FRAGMENT)
precision mediump float;
uniform sampler2D Texture; varying vec2 uv;
"""
FILTERS = {
    # the slow screen of a handheld, done by a filter: the two pictures before
    "previous": ("uniform sampler2D PrevTexture; uniform sampler2D Prev1Texture;\n"
                 "void main() { gl_FragColor = 0.5 * texture2D(Texture, uv) + 0.3 * texture2D(PrevTexture, uv)"
                 " + 0.2 * texture2D(Prev1Texture, uv); }\n#endif\n", ""),
    # reaches six pictures back, more textures than RetroArch starts with, and counts the frames
    "older": ("uniform sampler2D Prev2Texture; uniform sampler2D Prev5Texture; uniform int FrameCount;\n"
              "void main() { float t = mod(float(FrameCount), 8.0) / 16.0;\n"
              " gl_FragColor = (0.5 - 0.5 * t) * texture2D(Texture, uv) + 0.25 * texture2D(Prev2Texture, uv)"
              " + 0.25 * texture2D(Prev5Texture, uv); }\n#endif\n", ""),
    # its own last output, as a phosphor that fades
    "feedback": ("uniform sampler2D FeedbackTexture;\n"
                 "void main() { gl_FragColor = 0.6 * texture2D(Texture, uv) + 0.4 * texture2D(FeedbackTexture, uv); }"
                 "\n#endif\n", "feedback_pass = 0\nscale_type0 = source\nscale0 = 1.0\n"),
}
CONFIG = """\
video_driver = "gl"
video_context_driver = "kms"
video_threaded = "true"
video_vsync = "true"
video_refresh_rate = "60.000000"
video_font_enable = "true"
video_shader_enable = "true"
auto_shaders_enable = "false"
menu_driver = "null"
menu_enable_widgets = "false"
audio_driver = "null"
audio_enable = "false"
input_driver = "test"
input_joypad_driver = "null"
notification_show_config_override_load = "false"
notification_show_autoconfig = "false"
config_save_on_exit = "false"
threaded_data_runloop_enable = "false"
rewind_enable = "true"
rewind_granularity = "1"
fastforward_ratio = "0.000000"
fastforward_frameskip = "false"
pause_nonactive = "false"
input_save_state = "f2"
input_load_state = "f4"
input_rewind = "r"
input_hold_fast_forward = "l"
input_pause_toggle = "p"
input_frame_advance = "k"
"""
# the player's keys, by the number of the reading of the pad: (first, last, key of libretro.h)
SAVE, LOAD, REWIND, FAST, PAUSE, STEP = 283, 285, ord("r"), ord("l"), ord("p"), ord("k")
KEYS = [(100, 108, SAVE), (180, 188, LOAD), (260, 268, LOAD), (330, 380, REWIND), (430, 500, FAST), (540, 548, PAUSE),
        (570, 578, STEP), (600, 608, STEP), (630, 638, STEP), (660, 668, PAUSE), (700, 708, LOAD), (760, 800, REWIND)]


def run(folder):
    filters = folder / "filters"
    filters.mkdir(exist_ok=True)
    for name, (fragment, extra) in FILTERS.items():
        (filters / f"{name}.glsl").write_text(VERTEX + fragment)
        (filters / f"{name}.glslp").write_text(f'shaders = 1\nshader0 = "{name}.glsl"\n{extra}')
    steps = sorted((f, a, key) for first, last, key in KEYS for f, a in ((first, 1), (last, 2)))
    (folder / "keys.ratst").write_text(json.dumps([{"frame": f, "action": a, "param_num": k} for f, a, k in steps]))
    (folder / "test.cfg").write_text(CONFIG)
    (folder / "player.cfg").write_text(CONFIG + f'test_input_file_general = "{folder}/keys.ratst"\n')
    for version in VERSIONS:
        for case, more in CASES.items():
            env = dict(os.environ, HOME=str(folder / "home"), EGL_PLATFORM="surfaceless", LIBGL_ALWAYS_SOFTWARE="1",
                       GALLIUM_DRIVER="llvmpipe", RA_TEST_LOG=str(folder / f"{version}-{case}.log"),
                       RA_TEST_CASE=case.split("-")[0], RA_TEST_FILTERS=str(filters), **more)
            r = subprocess.run([folder / f"retroarch-{version}", "-v", "-c", folder / ("player.cfg" if case == "player" else "test.cfg"), "-L",
                                folder / "picture_core.so"], env=env, capture_output=True, text=True, timeout=60)
            (folder / f"{version}-{case}.txt").write_text(r.stdout + r.stderr)
            print(version, case, "exit", r.returncode, *[x for x in r.stderr.splitlines() if x.startswith("TEST:")], flush=True)


def shown(folder, version, case):
    """(checksum, uploads, label) of each picture that reached the screen."""
    lines = [x.split() for x in (folder / f"{version}-{case}.log").read_text().splitlines() if x[0] != "#"]
    return [(x[1], int(x[2].split("=")[1]), x[3].split("=")[1]) for x in lines]


def late(rows):
    """Repeats after a drop: (as the dropped picture, all). The label names the picture that should be seen."""
    sums = {}
    for s, _, label in rows:
        if label.startswith("id"):
            sums.setdefault(label, []).append(s)
    groups = [v for v in sums.values() if len(v) > 1]
    return sum(len(set(v)) == 1 for v in groups), len(groups)


def check(folder):
    bad = []

    def expect(ok, text):
        print("ok  " if ok else "FAIL", text)
        if not ok:
            bad.append(text)

    for case in ("list", "list-16bit"):
        old = shown(folder, "before", case)
        expect(len(old) >= 600 and len({r[0] for r in old}) > 150, f"{case}: {len(old)} pictures, {len({r[0] for r in old})} different")
        for version in ("0038", "0039"):
            new = shown(folder, version, case)
            differ = [i for i, (a, b) in enumerate(zip(old, new)) if a[0] != b[0]]
            expect(len(old) == len(new) and not differ, f"{case}, {version}: the same pictures, {len(differ)} different {differ[:5]}")
            a, b = sum(r[1] for r in old), sum(r[1] for r in new)
            fresh = sum(r[2] == "new" for r in new)
            expect(fresh <= b <= fresh + 40 and a > b, f"{case}, {version}: {a} uploads before, {b} now, {fresh} new pictures")
        for version in ("broken-command", "broken-size"):
            new = shown(folder, version, case)
            differ = sum(a[0] != b[0] for a, b in zip(old, new))
            expect(differ > 0, f"{case}, {version}: caught, {differ} pictures different")
    old = shown(folder, "before", "player")
    did = {k: int(v) for k, v in re.findall(r"(\w+)=(\d+)", (folder / "before-player.txt").read_text().split("TEST: done")[-1])}
    expect(did["back"] > 60 and did["loads"] > 60 and did["fast"] > 40 and did["stops"] >= 4,
           f"player: {did['loads']} states loaded, {did['back']} steps back, {did['fast']} frames in fast forward, "
           f"stopped {did['stops']} times (a pause and 3 steps of one frame), {len(old) - did['calls']} pictures shown meanwhile")
    for version in ("0038", "0039"):
        new = shown(folder, version, "player")
        expect([r[0] for r in old] == [r[0] for r in new] and sum(r[1] for r in new) < sum(r[1] for r in old),
               f"player, {version}: the same {len(old)} pictures; {sum(r[1] for r in old)} uploads before, {sum(r[1] for r in new)} now")
    old, one, two = (shown(folder, v, "drop") for v in ("before", "0038", "0039"))
    expect([r[0] for r in old] == [r[0] for r in one], f"drop, 0038: the same {len(old)} pictures as before")
    (n0, all0), (n2, all2) = late(old), late(two)
    expect(n0 < all0, f"drop, before: the dropped picture is missing in {all0 - n0} of {all0} groups")
    expect(n2 == all2 == all0 and all2 > 25, f"drop, 0039: the right picture in {n2} of {all2} groups")
    return 1 if bad else 0


if __name__ == "__main__":
    where = Path(sys.argv[2]).resolve()
    sys.exit(run(where) if sys.argv[1] == "run" else check(where))
