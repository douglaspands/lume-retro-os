"""The paths of the config when the folder of the program is lost (patch 0046).

  app_dir.py <folder for the runs> <retroarch without the patch> <retroarch with it>

As on a console in a test: a RetroArch is bound over another file and started, the bind is unmounted while
it runs, and it saves its config at the end. In a user and mount namespace of its own, so nothing is mounted
outside this process. The two RetroArch are the ones of pads.py.
"""
import ctypes
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

MS_BIND, MS_REC, MS_PRIVATE, MNT_DETACH = 4096, 16384, 1 << 18, 2
CONFIG = """video_driver = "null"
audio_driver = "null"
input_driver = "null"
input_joypad_driver = "null"
menu_driver = "null"
pause_nonactive = "false"
config_save_on_exit = "true"
"""
libc = ctypes.CDLL(None, use_errno=True)


def call(name, *args):
    if getattr(libc, name)(*args):
        raise OSError(ctypes.get_errno(), name)


def play(d, program, mounted_from=None):
    """One short run: (what /proc said the program was at the end, the paths left in the config)."""
    if mounted_from:
        call("mount", str(mounted_from).encode(), str(program).encode(), None, MS_BIND, None)
    p = subprocess.Popen([program, "-c", d / "ra.cfg", "-L", d.parent / "pads/pad_core.so", d.parent / "pads/game.bin"],
                         env=dict(os.environ, HOME=str(d / "home"), XDG_CONFIG_HOME=str(d / "home/.config")),
                         stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(0.7)
    if mounted_from:
        call("umount2", str(program).encode(), MNT_DETACH)
    exe = os.readlink(f"/proc/{p.pid}/exe")
    p.terminate()
    assert p.wait(30) == 0
    return exe, dict(re.findall(r'^(\w+) = "([:~]?/.*)"$', (d / "ra.cfg").read_text(), re.M))


def main():
    where, before, after = (Path(a).resolve() for a in sys.argv[1:4])
    uid, gid = os.getuid(), os.getgid()
    os.unshare(os.CLONE_NEWUSER | os.CLONE_NEWNS)
    for name, text in (("setgroups", "deny"), ("uid_map", f"0 {uid} 1"), ("gid_map", f"0 {gid} 1")):
        Path("/proc/self", name).write_text(text)
    call("mount", b"none", b"/", None, MS_REC | MS_PRIVATE, None)
    d = where / "app_dir"
    bad = 0
    left = {}
    for name, binary in (("without", before), ("with", after)):
        shutil.rmtree(d, ignore_errors=True)
        (d / "home/.config/retroarch/config").mkdir(parents=True)
        (d / "bin").mkdir()
        program = d / "bin/retroarch"
        shutil.copy2(after, program)
        (d / "ra.cfg").write_text(CONFIG + f'rgui_config_directory = "{d}/home/.config/retroarch/config"\n')
        exe, paths = play(d, program, binary)
        left[name] = (d / "ra.cfg").read_text()
        wrong = {k: v for k, v in paths.items() if v.startswith(":")}
        print(f"{name} the patch: /proc says {exe!r}, {len(paths)} paths, {len(wrong)} with a colon;",
              "rgui_config_directory =", paths["rgui_config_directory"].replace(str(d), "<run>"))
        bad += bool(wrong) != (name == "without")
    # the damaged config, at the next start of the program in its place
    for name, binary in (("without", before), ("with", after)):
        shutil.rmtree(d / "bin")   # the run before made the folders it did not find
        (d / "bin").mkdir()
        shutil.copy2(binary, program)
        (d / "ra.cfg").write_text(left["without"])
        exe, paths = play(d, program)
        got = paths["rgui_config_directory"]
        print(f"the damaged config, {name} the patch: rgui_config_directory =", got.replace(str(d), "<run>"))
        bad += (got == "~/.config/retroarch/config") != (name == "with")
    print("FAILED" if bad else "all as expected")
    return bool(bad)


if __name__ == "__main__":
    sys.exit(main())
