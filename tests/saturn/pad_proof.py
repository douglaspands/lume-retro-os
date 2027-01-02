"""The pads and the button profiles of the Saturn of the R36S in the whole emulator (controller-profiles
2.3), on a PC: saturn-run opens it with each choice of tests/fixtures/pad-keys.txt, a virtual joystick
presses the buttons of the console (pad_probe.c), and the bytes of the emulated port must be the ones
the core of the GA36 makes.

    pad_proof.py <work folder> <image> <disc>

The work folder is the one of build-native.sh, whose binary must keep its symbols; the image is a
container of the PC's architecture with the libraries of the emulator, gcc and SDL2's files; the disc
is a free one (tests/yabause/make_disc.py). It proves nothing about the console: its speed, its GPU,
the recompiler and the real pad are not here.
"""
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
PAD_KEYS = REPO / "tests/fixtures/pad-keys.txt"

# the core of the GA36 (libretro.c): the Saturn button of each button of RetroArch's pad, and where it
# is in the port (0 = pressed): byte and bit after the id of the pad
GA36 = {"y": "A", "b": "B", "a": "C", "l": "X", "x": "Y", "r": "Z", "l2": "L", "r2": "R"}
BIT = {"B": (0, 0x01), "C": (0, 0x02), "A": (0, 0x04), "L": (1, 0x08), "Z": (1, 0x10), "Y": (1, 0x20),
       "X": (1, 0x40), "R": (1, 0x80)}
# the buttons of the persona, as SDL counts them
PERSONA = ["b", "a", "x", "y", "l", "r", "l2", "r2"]
PLACE = "y:y,x:x,b:b,a:a,l:l,r:r,l2:l2,r2:r2"


def choices():
    out, name = [], None
    for line in PAD_KEYS.read_text().splitlines():
        if line.startswith("[saturn ") and line.split("]")[0].endswith(" yabause"):
            name = line.split()[1] + " " + line.split()[2]
            out.append([name, None, None])
        elif line.startswith("["):
            name = None
        elif name and line.startswith("lume_pad_map="):
            out[-1][1] = line.split("=", 1)[1]
        elif name and line.startswith("lume_pad_type_p1="):
            out[-1][2] = line.split("=", 1)[1]
    return out


def expected(text, kind):
    """The steps of pad_probe.c as the core of the GA36 answers them."""
    to = dict(x.split(":") for x in text.split(","))

    def port(saturn=None, x=None, y=None):
        bits = [0xFF, 0xFF]
        if saturn:
            bits[BIT[saturn][0]] &= ~BIT[saturn][1]
        if kind != "5":    # the stick of a digital pad is its d-pad (this emulator, as today)
            bits[0] &= ~((0x80 if x == 255 else 0) | (0x10 if y == 0 else 0))
            return bytes([0xF1, 0x02, *bits])
        return bytes([0xF1, 0x16, *bits, 128 if x is None else x, 128 if y is None else y,
                      255 * (saturn == "R"), 255 * (saturn == "L")])

    steps = {"rest 0": port(), "rest 1": port(), "stick 0": port(x=255, y=0)}
    for n, button in enumerate(PERSONA):
        steps[f"button {n}"] = port(None if to[button] == "-" else GA36[to[button]])
    return steps


def main():
    work, image, disc = Path(sys.argv[1]).resolve(), sys.argv[2], Path(sys.argv[3]).resolve()
    pod = ["podman", "run", "--rm", "--network=none", "--cpus=2", "--security-opt", "label=disable",
           "-v", f"{work}:/w", "-v", f"{REPO}:/repo:ro", "-v", f"{disc}:/disc.iso:ro"]
    setup = ("gcc -O2 -shared -fPIC -o /w/pad.so /repo/tests/saturn/pad_probe.c -lSDL2 -ldl && "
             "nm /w/build/src/retro_arena/yabasanshiro | grep ' PORTDATA1$'")
    r = subprocess.run([*pod, image, "sh", "-c", setup], capture_output=True, text=True)
    if r.returncode:
        sys.exit(r.stdout + r.stderr)
    (work / "emulator").write_text('#!/bin/sh\nexec env LD_PRELOAD=/w/pad.so timeout 300 '
                                   '/w/build/src/retro_arena/yabasanshiro "$@"\n')
    (work / "emulator").chmod(0o755)
    env = {"PAD_PORT": r.stdout.split()[0], "LUME_SATURN_BIN": "/w/emulator", "LUME_PERSONA": "/none",
           "LUME_SATURN_PAD": "/repo/aports/lume-games/files/usr/share/lume/factory/saturn/es_input.cfg",
           "LUME_BIOS": "/none", "SATURN_SH2": "interpreter", "XDG_RUNTIME_DIR": "/run/xdg",
           "HOME": "/root", "SDL_VIDEO_DRIVER": "offscreen", "SDL_VIDEODRIVER": "offscreen",
           "EGL_PLATFORM": "surfaceless", "LIBGL_ALWAYS_SOFTWARE": "1",
           "GALLIUM_DRIVER": "llvmpipe", "SDL_AUDIO_DRIVER": "dummy", "SDL_AUDIODRIVER": "dummy"}

    def run(name, text, kind, saves="/run/saves", want=None, **more):
        chosen = {"LUME_PAD_MAP": text, "LUME_PAD_TYPE": kind} if text else {}
        flags = [x for k, v in (env | chosen | more | {"LUME_SAVES": saves}).items() for x in ("-e", f"{k}={v}")]
        r = subprocess.run([*pod, *flags, image, "nice", "-n", "19", "sh",
                            "/repo/aports/lume-games/files/usr/libexec/lume/saturn-run", "/disc.iso"],
                           capture_output=True, text=True)
        log = r.stdout + r.stderr
        (work / f"pad-{name.replace(' ', '-')}.log").write_text(log)
        got = {}
        for line in log.splitlines():
            if line.startswith("PAD ") and len(line.split()) == 4:
                _, what, n, data = line.split()
                got[f"{what} {n}"] = bytes.fromhex(data)
        want = want or expected(text or PLACE, kind or "1")
        bad = [f"{k}: got {got[k][:len(v)].hex() if k in got else None}, want {v.hex()}"
               for k, v in want.items() if k not in got or got[k][:len(v)] != v]
        print("FAILED" if bad else "ok", name, *bad, sep="\n    " if bad else " ", flush=True)
        return not bad

    good = [run("nothing chosen", None, None)]
    good += [run(*c) for c in choices()]
    # a state carries the pad it was made with; the game goes on with the one chosen now
    for name, before, now in (("state of digital now 3D", "1", "5"), ("state of 3D now digital", "5", "1")):
        folder = f"/w/states-{before}"
        subprocess.run(["rm", "-rf", work / f"states-{before}"], check=True)
        good.append(run(f"{name}, saving", PLACE, before, folder, PAD_KEY="F2:40", PAD_FIRST="120"))
        made = list((work / f"states-{before}").rglob("*.yss"))
        good.append(len(made) == 1)
        good.append(run(name, PLACE, now, folder, PAD_KEY="F4:40", PAD_FIRST="120"))
        log = (work / f"pad-{name.replace(' ', '-')}.log").read_text()
        # the state was really loaded: read to its end, the two memories of the console included
        loads = [[int(x) for x in line.split()[1:]] for line in log.splitlines() if line.startswith("STATE ")]
        good.append(len(loads) == 1 and loads[0][1] == loads[0][2] and loads[0][0] > 2 << 20)
        print("    states:", len(made), "| bytes read, position, size:", loads, flush=True)
    print("ALL OK" if all(good) else "FAILED", f"{sum(good)} of {len(good)}")
    sys.exit(not all(good))


if __name__ == "__main__":
    main()
