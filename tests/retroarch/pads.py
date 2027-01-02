"""The button profiles in RetroArch (patch 0045, controller-profiles 2.2), with a pad played by a script.

  pads.py <folder for the runs> <retroarch without the patch> <retroarch with it>

Both are the patched source of aports/retroarch without a screen: ./configure with the drivers of the
screen and of the sound off, --enable-test_drivers and --enable-networking. Ends with 1 when something is
not as expected:
  - each line of tests/fixtures/pad-keys.txt: every button and half axis arrives where the map says, the
    core gets the pad type and the options;
  - without the keys: the same buttons, types and options as without the patch, and the same files left;
  - with the keys: the config, the options and the mapping of the core are left as without them;
  - LUME_PAD_MAP: another map in the running game, also while it is paused.
"""
import json
import os
import shutil
import socket
import subprocess
import sys
import tarfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
sys.path.insert(0, str(REPO / "src"))
from lume_tool.paths import cache_dir   # noqa: E402

BUTTONS = ["b", "y", "select", "start", "up", "down", "left", "right", "a", "x", "l", "r", "l2", "r2", "l3", "r3"]
AXES = ["l_x+", "l_x-", "l_y+", "l_y-", "r_x+", "r_x-", "r_y+", "r_y-"]
IDS = BUTTONS + AXES
PUSH = 20000
CONFIG = """video_driver = "null"
audio_driver = "null"
input_driver = "test"
input_joypad_driver = "test"
menu_driver = "null"
pause_nonactive = "false"
netplay_public_announce = "false"
log_verbosity = "true"
input_autodetect_enable = "true"
input_player1_analog_dpad_mode = "1"
input_player2_analog_dpad_mode = "1"
fastforward_ratio = "0"
"""
# a mapping the player saved: L acts as X, the pad has six buttons
MAPPING = 'input_player1_btn_l = "9"\ninput_libretro_device_p1 = "513"\n'
bad = []


def expect(ok, text, more=""):
    if not ok:
        bad.append(text)
    print("ok  " if ok else "FAIL", text, "" if ok else more, flush=True)


def build(folder):
    with tarfile.open(cache_dir() / "distfiles/retroarch-1.22.2.tar.gz") as tar:
        for h in ("boolean.h", "retro_inline.h", "libretro.h", "retro_common_api.h"):
            (folder / h).write_bytes(tar.extractfile(f"RetroArch-1.22.2/libretro-common/include/{h}").read())
    subprocess.run(["cc", "-shared", "-fPIC", "-Wall", "-Werror", "-I", folder, "-o", folder / "pad_core.so", HERE / "pad_core.c"], check=True)
    (folder / "game.bin").write_bytes(b"x")
    pad = ['input_driver = "test"', 'input_device = "Test joypad device 1"', 'input_vendor_id = "121"', 'input_product_id = "6"']
    pad += [f'input_{n}_btn = "{i}"' for i, n in enumerate(BUTTONS)]
    for i, s in enumerate(("l_x", "l_y", "r_x", "r_y")):
        pad += [f'input_{s}_plus_axis = "+{i}"', f'input_{s}_minus_axis = "-{i}"']
    (folder / "auto/test").mkdir(parents=True)
    (folder / "auto/test/pad.cfg").write_text("\n".join(pad) + "\n")


def script(steps):
    """(first frame, last frame, name of the button or half axis)"""
    s = [dict(frame=0, action=1, param_num=0, param_str="Test joypad device 1 (0079:0006)")]
    for first, last, name in steps:
        if name in BUTTONS:
            bit = 1 << BUTTONS.index(name)
            s += [dict(frame=first, action=16, param_num=bit), dict(frame=last, action=32, param_num=bit)]
        else:
            i = AXES.index(name)
            s += [dict(frame=first, action=1000 + i // 2, param_num=(-PUSH if i & 1 else PUSH) & 0xFFFF),
                  dict(frame=last, action=1000 + i // 2, param_num=0)]
    return json.dumps(sorted(s, key=lambda a: a["frame"]))


def start(folder, binary, steps, keys=(), mapping=None, options=None, config="", frames=None):
    d = folder / "run"   # always the same one: the config names it
    shutil.rmtree(d, ignore_errors=True)
    (d / "config/Pad Probe").mkdir(parents=True)
    (d / "remaps/Pad Probe").mkdir(parents=True)
    (d / "pad.json").write_text(script(steps))
    (d / "ra.cfg").write_text(CONFIG + config + "".join(f'{k} = "{v}"\n' for k, v in (x.split("=", 1) for x in keys))
                              + f'input_remapping_directory = "{d}/remaps"\nrgui_config_directory = "{d}/config"\n'
                              f'joypad_autoconfig_dir = "{folder}/auto"\ntest_input_file_joypad = "{d}/pad.json"\n')
    if mapping:
        (d / "remaps/Pad Probe/Pad Probe.rmp").write_text(mapping)
    if options:
        (d / "config/Pad Probe/Pad Probe.opt").write_text(options)
    log = open(d / "log", "w")
    more = ["--max-frames", str(frames)] if frames else []
    return subprocess.Popen([binary, "-v", "-c", d / "ra.cfg", "-L", folder / "pad_core.so", *more, folder / "game.bin"], stdout=log, stderr=log,
                            env=dict(os.environ, HOME=str(d), XDG_CONFIG_HOME=str(d / ".config"), PROBE_OUT=str(d / "out")))


def read(folder):
    """The last pad type of each port, the options, and (frame, buttons, axes) of each frame."""
    lines = [x for x in (folder / "run/out").read_text().split("\n")[:-1]]
    types = dict(tuple(map(int, x.split()[1:])) for x in lines if x.startswith("type"))
    options = dict(x[7:].split("=", 1) for x in lines if x.startswith("option "))
    rows = [(int(r[0]), int(r[1], 16), [int(v) for v in r[2:]]) for r in (x.split() for x in lines if x[:1].isdigit())]
    return types, options, rows


def names(row):
    """What the core saw in a frame, by the names of the map."""
    return ({n for i, n in enumerate(BUTTONS) if row[1] >> i & 1}
            | {AXES[2 * i + (v < 0)] for i, v in enumerate(row[2]) if v})


EACH = [(60 + 20 * n, 70 + 20 * n, name) for n, name in enumerate(IDS)]


def each(folder, binary, **kw):
    """Every button and half axis held alone: what the core saw while it was down."""
    assert start(folder, binary, EACH, frames=80 + 20 * len(IDS), **kw).wait(60) == 0
    types, options, rows = read(folder)
    seen = {name: [names(r) for r in rows if first + 2 <= r[0] < last] for first, last, name in EACH}
    return types, options, seen


def files(folder):
    """What is left in the config, the options and the mappings, without the keys of the run."""
    d = folder / "run"
    out = {str(f.relative_to(d)): f.read_text() for f in (d / "ra.cfg", *sorted(d.glob("config/**/*.*")), *sorted(d.glob("remaps/**/*.*")))}
    out["ra.cfg"] = [x for x in out["ra.cfg"].splitlines() if not x.startswith(("lume_pad_", "lume_core_options"))]
    return out


def profiles(folder, new):
    """Each line of the frozen keys, as the launcher sends it."""
    blocks = []
    for line in (REPO / "tests/fixtures/pad-keys.txt").read_text().splitlines():
        if line.startswith("["):
            blocks.append((line, []))
        elif not line.startswith("#"):
            blocks[-1][1].append(line)
    for title, keys in blocks:
        kv = dict(k.split("=", 1) for k in keys)
        to = {n: n for n in IDS} | dict(p.split(":") for p in kv["lume_pad_map"].split(","))
        turbo = title.endswith("] turbo")
        types, options, seen = each(folder, new, keys=keys + (["lume_turbo_xy=true"] if turbo else []), mapping=MAPPING)
        wrong = [f"{n}: {s}" for n, s in seen.items()
                 if not (turbo and n in "xy") and (not s or any(x != ({to[n]} - {"-"}) for x in s))]
        if turbo:
            wrong += [n for n, main in (("x", "a"), ("y", "b")) if {frozenset(x) for x in seen[n]} != {frozenset(), frozenset(main)}]
        given = dict(o.split("=", 1) for o in kv.get("lume_core_options", "").split(";") if o)
        wrong += [f"option {k}: {options.get(k)}" for k, v in given.items() if options.get(k) != v]
        wrong += [f"type {types}"] if types != {0: int(kv["lume_pad_type_p1"]), 1: int(kv["lume_pad_type_p2"])} else []
        expect(not wrong, title, wrong)
    print(f"     {len(blocks)} profiles")


def left_alone(folder, old, new):
    keys = ["lume_pad_map=y:l,x:x,b:y,a:b,l:r,r:a,l2:-,r2:-", "lume_pad_type_p1=517", "lume_pad_type_p2=517",
            "lume_core_options=picodrive_input1=6 button pad;parallel-n64-alt-map=enabled"]
    for label, kw in (("no file of the player", {}), ("a mapping of the player", dict(mapping=MAPPING)),
                      ("options of the player", dict(options='parallel-n64-alt-map = "disabled"\nprobe_other = "two"\n'))):
        kw["config"] = 'config_save_on_exit = "true"\nlume_turbo_xy = "false"\n'
        before, files_before = each(folder, old, **kw), files(folder)
        expect(each(folder, new, **kw) == before, f"without the keys, {label}: the same buttons, pad types and options")
        expect(len(files_before["ra.cfg"]) > 500 and "probe_other" in files_before["config/Pad Probe/Pad Probe.opt"],
               f"{label}: RetroArch wrote its config and the options")
        expect(files(folder) == files_before, f"without the keys, {label}: the same files left")
        got = each(folder, new, keys=keys, **kw)
        left = files(folder)
        expect(got[0] == {0: 517, 1: 517} and got[1]["picodrive_input1"] == "6 button pad" and got[2]["l"][0] == {"r"}
               and got[1]["probe_other"] == before[1]["probe_other"], f"with the keys, {label}: in force", got)
        if "mapping" in kw:   # without the profile RetroArch writes it again, with all its lines
            expect(left.pop("remaps/Pad Probe/Pad Probe.rmp") == MAPPING, f"with the keys, {label}: the mapping was not touched")
            files_before.pop("remaps/Pad Probe/Pad Probe.rmp")
        expect(left == files_before, f"with the keys, {label}: the config and the options as without them",
               [k for k in left if left[k] != files_before.get(k)])
    for text in ("y:l,x", "y:l,q:x", "y:l,y:x", "y:l,", "y:", ":y", "y:l, x:x"):
        _, _, seen = each(folder, new, keys=[f"lume_pad_map={text}"])
        expect(all(x == {n} for n, s in seen.items() for x in s), f"a map that is not understood ({text!r}) changes nothing")
    _, options, _ = each(folder, new, keys=["lume_core_options=picodrive_input1=9 buttons;nothing=1"])
    expect(options["picodrive_input1"] == "3 button pad", "a value the core does not have: its own option stays", options)


def live(folder, new):
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
        s.bind(("127.0.0.1", 0))
        port = s.getsockname()[1]
    config = (f'network_cmd_enable = "true"\nnetwork_cmd_port = "{port}"\nfastforward_ratio = "1.0"\nconfig_save_on_exit = "true"\n'
              'fps_show = "false"\nvrr_runloop_enable = "false"\n')
    pipe = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    pipe.settimeout(3)

    def ask(text):
        pipe.sendto(text.encode(), ("127.0.0.1", port))
        return pipe.recv(4096).decode()

    def now():
        time.sleep(0.4)
        return names(read(folder)[2][-1])

    def play(**kw):
        p = start(folder, new, [(30, 10 ** 6, "y")], config=config, **kw)
        for _ in range(100):
            time.sleep(0.1)
            if (folder / "run/out").exists() and len(read(folder)[2]) > 60:
                return p
        raise SystemExit("the game did not start")

    for label, kw in (("nothing chosen at the start", {}), ("a profile at the start", dict(keys=["lume_pad_map=y:x", "lume_pad_type_p1=517"])),
                      ("a mapping of the player", dict(mapping=MAPPING))):
        p = play(**kw)
        types = read(folder)[0]
        first = now()
        got = [first, ask("LUME_PAD_MAP y:l,x:x,b:y,a:b,l:r,r:a,l2:-,r2:-"), now(), ask("LUME_PAD_MAP y:l,nonsense"), now()]
        pipe.sendto(b"PAUSE_TOGGLE", ("127.0.0.1", port))
        time.sleep(0.5)
        still = len(read(folder)[2])
        got += [ask("LUME_PAD_MAP y:r2\n"), len(read(folder)[2]) - still < 3]
        pipe.sendto(b"PAUSE_TOGGLE", ("127.0.0.1", port))
        got += [now(), read(folder)[0] == types]
        pipe.sendto(b"QUIT", ("127.0.0.1", port))
        time.sleep(0.3)
        pipe.sendto(b"QUIT", ("127.0.0.1", port))
        p.wait(20)
        expect(got == [{"x"} if "keys" in kw else {"y"}, "LUME_PAD_MAP OK\n", {"l"}, "LUME_PAD_MAP ERROR map\n", {"l"},
                       "LUME_PAD_MAP OK\n", True, {"r2"}, True], f"LUME_PAD_MAP, {label}", got)
        cfg = (folder / "run/ra.cfg").read_text()
        expect("y:r2" not in cfg and "y:l" not in cfg, f"LUME_PAD_MAP, {label}: not in the config")
        if "mapping" in kw:
            expect((folder / "run/remaps/Pad Probe/Pad Probe.rmp").read_text() == MAPPING, "LUME_PAD_MAP: the mapping was not touched")


if __name__ == "__main__":
    where, before, after = (Path(a).resolve() for a in sys.argv[1:4])
    shutil.rmtree(where / "pads", ignore_errors=True)
    (where / "pads").mkdir(parents=True)
    build(where / "pads")
    profiles(where / "pads", after)
    left_alone(where / "pads", before, after)
    live(where / "pads", after)
    print("FAILED" if bad else "all as expected", *bad, sep="\n  ")
    sys.exit(bool(bad))
