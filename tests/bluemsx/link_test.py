"""neogeo-pocket-core 5.2: two consoles play one MSX or ColecoVision game in lockstep.

Builds tests/bluemsx/link_test.c with the core in the builder images and runs pairs of consoles,
joined by a fake netpacket, in one container (the ARM ones under qemu-user). No console, no
proprietary file.

    .venv/bin/python tests/bluemsx/link_test.py --tarball <blueMSX source> [--out cache/tmp/link]
        [--build] [--only <words of the names>] [--frames 10000] [--jobs 4]

--build compiles first (x86_64 with the sanitizers, x86_64, the core before the key maps, aarch64
and armv7). A test is a name and a function; --only picks the ones whose name has any of the words.
The exit status is 0 only when all pass.
"""

import argparse
import re
import shlex
import shutil
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
CASES = "cbios-msx cbios-msx2 cbios-msx2+ msx msx2 msx2+ coleco msx-disk".split()
HALF_DRAWN = 5  # pictures with a line that was half drawn when the machine was sent (equal_test.c)
OUT = Path()
FRAMES = 10000  # in lockstep


class Failed(Exception):
    pass


def need(condition, text):
    if not condition:
        raise Failed(text)


def podman(arch, args, script):
    command = ["podman", "run", "--rm", "--network=none", "-v", f"{REPO}:/repo:ro,z", "-v", f"{OUT}:/out:z", *args,
               f"localhost/lume-builder:3.25-{arch}", "nice", "-n", "15", "sh", "-c", script]
    return subprocess.run(command, capture_output=True, text=True, errors="replace")


class Console:
    """What one side left: its trace, log and save files."""

    def __init__(self, folder, number):
        self.lines = {}
        trace = folder / f"{number}.trace"
        for line in trace.read_text().splitlines() if trace.exists() else []:
            fields = line.split()
            if len(fields) == 5:
                self.lines[int(fields[0]), int(fields[1])] = fields[2:]
        self.log = (folder / f"{number}.log").read_text(errors="replace")
        # from the frame in which the match ended (the other side closed first) this side plays alone
        for frame, sync in re.findall(r"match over on frame (\d+) of sync (\d+)", self.log):
            self.lines = {k: v for k, v in self.lines.items() if k[0] != int(sync) or k[1] < int(frame)}
        # frames in lockstep in which each EC_* key or joystick line was down
        found = re.search(r"down in lockstep:(.*)", self.log)
        self.down = {int(k): int(v) for k, v in re.findall(r"(\d+)=(\d+)", found[1] if found else "")}
        self.work = folder / str(number) / "work"
        self.bios = folder / str(number) / "bios"

    def says(self, text):
        return self.log.count(text)

    def saves(self):
        names = [p for p in self.work.iterdir() if p.suffix in (".cmos", ".SRAM", ".sram", ".sav")]
        return {p.name: p.read_bytes() for p in names}


def files_case(case):
    """The case of equal_test.c that writes the files of this one."""
    return "msx-disk" if case == "msx-disks" else case


def pair(name, case, one, two=None, *, frames=None, frames2=None, arch=("x86_64", "x86_64"), case2=None,
         prepare="", check=True, limit=600):
    """Run two consoles with the options `one` and `two`; `prepare` is shell, in /run-<name>."""
    folder = OUT / "run" / name
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    here = f"/out/run/{name}"
    frames = frames or FRAMES
    lines = ["set -e", f"cd {here}"]
    for n, c in ((1, case), (2, case2 or case)):
        lines += [f"mkdir -p {n}/bios {n}/work", f"cp -r /out/seed/. {n}/bios/",
                  f"/out/x86_64/link_test files {n}/bios {n}/work {files_case(c)}"]
    lines.append(prepare)
    peers = []
    for n, c, count, options in ((1, case, frames, one), (2, case2 or case, frames2 or frames, one if two is None else two)):
        words = [f"/out/{arch[n - 1]}/link_test", "peer", c, f"{n}/bios", f"{n}/work", str(count), str(n),
                 f"{n}.trace", *shlex.split(options)]
        # each side keeps its own log
        peers.append(["/bin/sh", "-c", f'exec "$@" > {n}.log 2>&1', "sh", *words])
    lines.append(shlex.join(["/out/x86_64/link_test", "pair", str(limit), *peers[0], "--", *peers[1]]))
    environment = ["-e", "ASAN_OPTIONS=detect_leaks=0", "-e", "UBSAN_OPTIONS=print_stacktrace=1:halt_on_error=0"]
    if not check:
        environment += ["-e", "LUME_NO_PROGRAM_CHECK=1"]
    result = podman("x86_64", environment, "\n".join(lines))
    consoles = [Console(folder, n) for n in (1, 2)]
    if result.returncode:
        tail = "\n".join("   " + x for c in consoles for x in c.log.splitlines()[-12:])
        raise Failed(f"{result.stdout}{result.stderr}\n{tail}")
    for c in consoles:
        # the core reads the colour of some sprites past palette[16], inside its own structure: only
        # the picture, and as before the link
        bad = [x for x in c.log.splitlines() if ("runtime error" in x and "'Pixel [16]'" not in x)
               or "AddressSanitizer" in x]
        need(not bad, f"sanitizer: {bad[:3]}")
    return consoles


def equal(consoles, least, epochs=None):
    """Every frame that both played in lockstep is the same."""
    one, two = consoles
    both = sorted(one.lines.keys() & two.lines.keys())
    if epochs:
        both = [k for k in both if k[0] in epochs]
    need(len(both) >= least, f"only {len(both)} frames in lockstep, {least} wanted")
    wrong = [[k for k in both if one.lines[k][i] != two.lines[k][i]] for i in range(3)]
    need(len(wrong[0]) <= HALF_DRAWN, f"{len(wrong[0])} pictures differ, from {wrong[0][:3]}")
    need(not wrong[1], f"{len(wrong[1])} frames of sound differ, from {wrong[1][:3]}")
    need(not wrong[2], f"{len(wrong[2])} machines differ, from {wrong[2][:3]}")
    states = sum(one.lines[k][2].strip("0") != "" for k in both)
    pictures = len({one.lines[k][0] for k in both})
    return f"{len(both)} frames equal ({states} machines, {pictures} pictures; {len(wrong[0])} half drawn)"


def sizes(consoles):
    sync = re.findall(r"sync \d+: machine of (\d+) bytes, (\d+) sent, .*?, (\d+) ms", consoles[0].log)
    guest = re.findall(r"loaded the host's machine.*?(\d+) ms", consoles[1].log)
    alone = re.search(r"in lockstep after (\d+) frames alone, (\d+) ms", consoles[1].log)
    return (f"machine {sync[0][0]} -> {sync[0][1]} bytes, host {sync[0][2]} ms, guest {guest[0]} ms, "
            f"join to first frame {alone[2]} ms")


TESTS = {}


def test(name):
    def add(function):
        TESTS[name] = function
        return function
    return add


# ---- the same machine ---------------------------------------------------------------------

def play(name, case, arch=("x86_64", "x86_64"), options="", frames=None, **more):
    frames = frames or FRAMES
    options += f" -locked {frames + 5}"
    two = pair(name, case, options, f"-join 300 {options}", arch=arch, frames=20 * frames, **more)
    need(not two[0].says("desync:"), "desync in the log")
    text = equal(two, frames)
    return f"{text}; {sizes(two)}"


for _case in CASES:
    test(f"equal-{_case}")(lambda c=_case: play(f"equal-{c}", c))
for _case in ("cbios-msx2+", "msx", "msx2", "coleco", "msx-disk"):
    test(f"arm-host64-{_case}")(lambda c=_case: play(f"arm-host64-{c}", c, ("aarch64", "armv7"), limit=3000))
    test(f"arm-host32-{_case}")(lambda c=_case: play(f"arm-host32-{c}", c, ("armv7", "aarch64"), limit=3000))
for _ms in (0, 2, 10):
    test(f"delay-{_ms}")(lambda ms=_ms: play(f"delay-{ms}", "msx2", options=f"-delay {ms} -jitter {ms / 2}"))


@test("delay-60hz")
def _delay_60hz():
    text = []
    for ms in (0, 2, 10):
        two = pair(f"delay-60hz-{ms}", "msx2", f"-hz 60 -delay {ms} -jitter {ms / 2}", frames=1800)
        text.append(f"{ms} ms: {equal(two, 1500)}, "
                    f"{sum(int(x) for x in re.findall(r'(\d+) shown twice', two[1].log))} shown twice")
    return "; ".join(text)


@test("late-join")
def _late_join():
    two = pair("late-join", "msx2+", "-hz 60 -delay 2", "-join 1500 -hz 60 -delay 2", frames=3000)
    return equal(two, 1300) + "; " + sizes(two)


# ---- no match --------------------------------------------------------------------------------

def refused(name, reason, *args, **more):
    two = pair(name, *args, frames=1500, **more)
    need(not two[0].lines and not two[1].lines, "frames in lockstep")
    for console in two:
        need(console.says(f"match refused: {reason}") == 1, f"no line about {reason!r}: {console.log[-600:]}")
        need(re.search(r"1500 calls, 1500 played", console.log), "it did not go on alone")
    return f"refused on both: {reason}"


@test("refuse-game")
def _refuse_game():
    return refused("refuse-game", "another game", "msx2", "", prepare="printf x >> 2/work/msx2.rom")


@test("refuse-bios")
def _refuse_bios():
    change = "printf x | dd of=2/bios/MSX2.rom bs=1 seek=20000 conv=notrunc 2>/dev/null"
    return refused("refuse-bios", "another machine or BIOS", "msx2", "", prepare=change)


@test("refuse-machine")
def _refuse_machine():
    return refused("refuse-machine", "another machine or BIOS", "msx2", "",
                   "-set 'bluemsx_msxtype=MSX2 - C-BIOS'")


@test("refuse-option")
def _refuse_option():
    text = []
    for n, option in enumerate(("bluemsx_nospritelimits=ON", "bluemsx_ym2413_enable=disabled",
                                "bluemsx_vdp_synctype=50Hz", "bluemsx_lume_pad=joystick",
                                "bluemsx_sound_io_enable=enabled")):
        refused(f"refuse-option-{n}", "other core options", "msx2", "", f"-set {option}")
        text.append(option.split("=")[0].removeprefix("bluemsx_"))
    return "refused: " + ", ".join(text)


@test("refuse-version")
def _refuse_version():
    return refused("refuse-version", "another version of the core", "msx2", "", "-version 1")


@test("refuse-old-core")
def _refuse_old_core():
    """The core before the key maps, with its own messages, on each side."""
    for name, arch in (("host", ("old", "x86_64")), ("guest", ("x86_64", "old"))):
        refused(f"refuse-old-core-{name}", "another version of the core", "msx2", "", arch=arch)
    return "refused on both, with the old core as host and as guest"


@test("refuse-disk")
def _refuse_disk():
    return refused("refuse-disk", "another game", "msx-disk", "",
                   prepare="printf x | dd of=2/work/disk.dsk bs=1 seek=300000 conv=notrunc 2>/dev/null")


# ---- the link drops ----------------------------------------------------------------------------

def goes_on(console, frames, least):
    played = int(re.search(rf"{frames} calls, (\d+) played", console.log)[1])
    need(played >= least, f"{played} of {frames} played")
    longest = int(re.search(r"longest call (\d+) ms", console.log)[1])
    return played, longest


@test("drop")
def _drop():
    text = []
    for who, action in ((1, "stop"), (2, "stop"), (1, "die"), (2, "die")):
        options = ["", ""]
        options[who - 1] = f"-at 1000:{action}"
        two = pair(f"drop-{who}-{action}", "msx2", *options, frames=2500)
        other = two[2 - who]
        need(other.says("match over") == 1, "no line about the end")
        played, longest = goes_on(other, 2500, 2400)
        equal(two, 700)
        text.append(f"player {who} {action}: longest call {longest} ms")
    return "; ".join(text)


@test("silent")
def _silent():
    """Paused for 7 s: the other goes on after 5 s, and both are in lockstep again when it is back."""
    text = []
    for who in (1, 2):
        options = ["-hz 60", "-hz 60"]
        options[who - 1] += " -at 600:pause=7000"
        two = pair(f"silent-{who}", "msx2", *options, frames=1500)
        need(two[2 - who].says("silent for 5 s"), "no line about the silence")
        need(two[0].says(": machine of") == 2, f"{two[0].says(': machine of')} machines sent, not 2")
        played, longest = goes_on(two[2 - who], 1500, 900)
        text.append(f"player {who} away: {equal(two, 700)}, longest call {longest} ms")
    return "; ".join(text)


@test("short-pause")
def _short_pause():
    two = pair("short-pause", "msx2", "-hz 60 -at 400:pause=2000", "-hz 60 -at 900:pause=3000", frames=1500)
    need(two[0].says(": machine of") == 1, "the machine was sent again")
    return equal(two, 900)


# ---- what a player can do in a match --------------------------------------------------------------

@test("actions")
def _actions():
    """Load and reset by the guest and load by the host: refused. Reset by the host: both."""
    two = pair("actions", "msx2", "-at 100:save -at 1000:load -at 1500:reset",
               "-at 100:save -at 900:load -at 1200:reset", frames=3000)
    need(two[0].says("save state load refused") == 1 and two[1].says("save state load refused") == 1, "load")
    need(two[1].says("reset refused") == 1, "reset of the guest")
    need(two[0].says("reset: player 2 gets") == 1 and two[0].says(": machine of") == 2, "reset of the host")
    need(not two[0].says("desync:"), "desync")
    return equal(two, 2500)


@test("options-later")
def _options_later():
    """An option that changes in a match waits for its end."""
    two = pair("options-later", "msx2", "-at 800:'set bluemsx_nospritelimits=ON'", "", frames=2000)
    need(not two[0].says("desync:"), "desync")
    return equal(two, 1500)


@test("keyboard")
def _keyboard():
    """Both type with the on-screen keyboard, the physical keys of the other go on."""
    text = []
    for case in ("msx2", "cbios-msx"):
        two = pair(f"keyboard-{case}", case, "-at 600:osk", "-at 1300:osk", frames=2500)
        need(not two[0].says("desync:"), "desync")
        one, other = two
        shared = [k for k in one.lines.keys() & other.lines.keys()]
        own = sum(one.lines[k][0] != other.lines[k][0] for k in shared)
        need(own > 300, f"the keyboard is on the screen of one console only: {own} pictures")
        need(not any(one.lines[k][1:] != other.lines[k][1:] for k in shared), "the machines differ")
        text.append(f"{case}: {len(shared)} frames equal, the keyboard on one screen in {own}")
    return "; ".join(text)


@test("disk-change")
def _disk_change():
    make = ("for n in 1 2; do cp $n/work/disk.dsk $n/work/two.dsk; "
            "printf other | dd of=$n/work/two.dsk bs=1 seek=5000 conv=notrunc 2>/dev/null; "
            "printf 'disk.dsk\\ntwo.dsk\\n' > $n/work/game.m3u; done")
    two = pair("disk-change", "msx-disks", "-at 1200:disk1", "-at 800:disk1", frames=3000, prepare=make)
    need(two[1].says("disk change refused") == 1, "the guest")
    need(two[0].says("disk change: player 2 gets") == 1, "the host")
    return equal(two, 2500)


# ---- key maps ----------------------------------------------------------------------------------------

EC_A, EC_Q, EC_W, EC_P, EC_M, EC_N, EC_F1, EC_CODE = 41, 27, 28, 36, 60, 59, 1, 71
JOY1, JOY2, KEYPAD1, KEYPAD2 = 100, 110, 120, 140  # up, down, left, right, button 1, 2; 0 to 9, *, #


def key_maps(name, case, one, two, only_one, only_two, nobody, frames=None, options="", **more):
    """Each player with a map: `only_one` and `only_two` are lines that only that map drives."""
    frames = frames or FRAMES
    options += f" -locked {frames + 5}"
    pair_of = pair(name, case, f"-keys '{one}' {options}", f"-join 300 -keys '{two}' {options}", frames=20 * frames, **more)
    need(not pair_of[0].says("desync:"), "desync in the log")
    text = equal(pair_of, frames)
    for console in pair_of:
        need(console.says("keys: user file:") == 1, "no line about the map")
        for line in only_one + only_two:
            need(console.down.get(line, 0) > frames // 100, f"line {line} is down in {console.down.get(line, 0)} frames")
        for line in nobody:
            need(not console.down.get(line), f"line {line} is down in {console.down.get(line)} frames")
    return text


# player 1 loses M, N and F1 and gets Q and Code; player 2 gets W and P besides its joystick
MSX_MAPS = ("x=q;y=joy2;start=code;b=none", "x=w;start=joy1;a=p;y=joy2;b=none", [EC_Q, EC_CODE, JOY1 + 5],
            [EC_W, EC_P, JOY2 + 4, JOY2 + 5], [EC_M, EC_N, EC_F1])
# the keypad of player 1: no 2 (X) and 9 on L1; of player 2: no * and 8 on Start
COLECO_MAPS = ("x=fire2;l1=9;l3=none;r3=none;a=none;b=none", "select=none;start=8;rs_right=fire1;a=none;b=star;l3=none",
               [KEYPAD1 + 9, JOY1 + 5], [KEYPAD2 + 8, KEYPAD2 + 10], [KEYPAD1 + 2, JOY1 + 4, KEYPAD2 + 1])

for _case in ("cbios-msx", "msx2", "msx2+"):
    test(f"maps-{_case}")(lambda c=_case: key_maps(f"maps-{c}", c, *MSX_MAPS))
test("maps-coleco")(lambda: key_maps("maps-coleco", "coleco", *COLECO_MAPS))
test("maps-sanitize")(lambda: "; ".join((
    key_maps("maps-sanitize-msx2", "msx2", *MSX_MAPS, frames=2500, arch=("asan", "asan")),
    key_maps("maps-sanitize-coleco", "coleco", *COLECO_MAPS, frames=2500, arch=("asan", "asan")))))
for _arch in (("aarch64", "armv7"), ("armv7", "aarch64")):
    test(f"arm-maps-{_arch[0]}")(lambda a=_arch: "; ".join((
        key_maps(f"arm-maps-{a[0]}-msx2", "msx2", *MSX_MAPS, arch=a, limit=3000),
        key_maps(f"arm-maps-{a[0]}-coleco", "coleco", *COLECO_MAPS, arch=a, limit=3000))))


@test("maps-one-side")
def _maps_one_side():
    """Only the guest has a map, and the host has the default."""
    two = pair("maps-one-side", "msx2", "", "-keys 'x=w'", frames=2000)
    need(not two[0].says("desync:"), "desync")
    need(all(c.down.get(EC_W) and c.down.get(EC_M) for c in two), "a map did not arrive")
    return equal(two, 1500)


@test("maps-change")
def _maps_change():
    """Both change their maps in the match, with buttons held, and it goes on."""
    two = pair("maps-change", "msx2", "-hz 200 -at 700:'keys x=q;a=w'", "-hz 200 -keys 'x=p' -at 1100:'keys x=code'", frames=2500)
    need(not two[0].says("desync:"), "desync")
    need(two[0].says(": machine of") == 1, "the machine was sent again")
    need(two[0].says("keys: user file:") == 1 and two[1].says("keys: user file:") == 2, "the changes are not in the log")
    for console in two:
        need(all(console.down.get(k) for k in (EC_M, EC_Q, EC_W, EC_P, EC_CODE)), f"keys: {console.down}")
    # one side can play a frame or two more before it hears that the other closed
    more = max(abs(two[0].down.get(k, 0) - two[1].down.get(k, 0)) for k in two[0].down.keys() | two[1].down.keys())
    need(more <= 2, f"a key is down {more} frames longer on one side")
    return equal(two, 2000)


@test("maps-keyboard")
def _maps_keyboard():
    """The on-screen keyboard of each one, with maps."""
    two = pair("maps-keyboard", "msx2", "-keys 'x=q' -at 600:osk", "-keys 'x=w' -at 1300:osk", frames=2500)
    need(not two[0].says("desync:"), "desync")
    one, other = two
    shared = one.lines.keys() & other.lines.keys()
    need(len(shared) > 2000 and not any(one.lines[k][1:] != other.lines[k][1:] for k in shared), "the machines differ")
    need(sum(one.lines[k][0] != other.lines[k][0] for k in shared) > 300, "no keyboard on the screen")
    need(all(c.down.get(EC_Q) and c.down.get(EC_W) for c in two), "a map did not arrive")
    return f"{len(shared)} frames equal"


# ---- desync -------------------------------------------------------------------------------------------

@test("desync")
def _desync():
    """One wrong byte: seen in the next window, sent again, equal after that."""
    two = pair("desync", "msx2", "-hz 300", "-hz 300 -at 1000:poke", frames=2500)
    need(two[0].says("desync:") == 1 and two[0].says(": machine of") == 2, "one desync, one more machine")
    return equal(two, 1000, {2})


@test("desync-limit")
def _desync_limit():
    pokes = " ".join(f"-at {n}:poke" for n in range(800, 9000, 1200))
    two = pair("desync-limit", "msx2", "", pokes, frames=9000)
    need(two[0].says("desync:") == 4 and two[0].says(": machine of") == 4, "4 desyncs, 3 more machines")
    for console in two:
        need(console.says("the consoles did not stay equal") == 1, "the end is not in the log")
        goes_on(console, 9000, 8500)
    return "3 machines sent again, then the match ended and both went on alone"


# ---- saves ------------------------------------------------------------------------------------------------

# the clock memory of the guest is another one from the start
OTHER_CLOCK = "head -c 52 /dev/zero | tr '\\0' '\\003' > 2/work/MSX2.cmos"


def saves(name, case, host="", guest="", prepare=""):
    """The saves of the guest are the ones it would have had by closing the game when it joined."""
    two = pair(name, case, f"-delay 1 {host}", f"-join 700 -delay 1 {guest}", frames=2500, prepare=prepare)
    alone = int(re.search(r"in lockstep after (\d+) frames alone", two[1].log)[1])
    folder = OUT / "run" / f"{name}-alone"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    script = "\n".join(["set -e", f"cd /out/run/{name}-alone", "mkdir -p 1/bios 1/work 2/bios 2/work",
                        "cp -r /out/seed/. 1/bios/", "cp -r /out/seed/. 2/bios/",
                        f"/out/x86_64/link_test files 1/bios 1/work {files_case(case)}",
                        f"/out/x86_64/link_test files 2/bios 2/work {files_case(case)}", prepare,
                        f"/out/x86_64/link_test alone {case} 2/bios 2/work {alone} 2 > 2.log 2>&1"])
    result = podman("x86_64", [], script)
    need(result.returncode == 0, result.stderr)
    (folder / "1.log").write_text("")
    want, have = Console(folder, 2).saves(), two[1].saves()
    need(want and want.keys() == have.keys(), f"files {sorted(want)} and {sorted(have)}")
    need(want == have, f"differ: {[k for k in want if want[k] != have[k]]}")
    host_saves = two[0].saves()
    # a host that died wrote nothing
    need("die" in host or any(host_saves[k] != have[k] for k in have if k in host_saves),
         "the host has the same saves: no proof")
    return f"{', '.join(sorted(have))}: as when the guest joined, after {alone} frames"


@test("saves-msx2")
def _saves_msx2():
    return saves("saves-msx2", "msx2", prepare=OTHER_CLOCK)


@test("saves-disk")
def _saves_disk():
    return saves("saves-disk", "msx-disk")


@test("saves-cartridge")
def _saves_cartridge():
    # a cartridge with a save memory that the state does not have
    fill = "for n in 1 2; do head -c 8192 /dev/zero | tr '\\0' $n > $n/work/msx2.sram; done"
    return saves("saves-cartridge", "msx2-sram", prepare=fill)


@test("saves-after")
def _saves_after():
    """After the match the guest goes on alone, on the machine of the host; a reset gives its own back."""
    return saves("saves-after", "msx2", "-at 1500:stop", prepare=OTHER_CLOCK) + "; " + saves("saves-die", "msx2", "-at 1500:die", prepare=OTHER_CLOCK)


# ---- damaged packets ------------------------------------------------------------------------------------------

@test("damage-bad")
def _damage_bad():
    """Packets that are never valid, on both sides, change nothing."""
    text = []
    for case in ("msx2", "coleco"):
        two = pair(f"damage-bad-{case}", case, "-damage bad", "-join 200 -damage bad", frames=3000,
                   arch=("asan", "asan"))
        need(not two[0].says("desync:"), "desync")
        text.append(f"{case}: {equal(two, 2000)}")
    return "; ".join(text)


@test("damage-any")
def _damage_any():
    """Also valid packets with other contents: the match may end, nothing breaks."""
    text = []
    for n, case in enumerate(("msx2", "msx-disk", "coleco")):
        two = pair(f"damage-any-{case}", case, "-damage any", f"-join {100 + n} -damage any", frames=4000,
                   arch=("asan", "asan"), check=False)
        need(len(two[0].lines) > 50, f"only {len(two[0].lines)} frames in lockstep")
        text.append(f"{case}: {len(two[0].lines)} frames in lockstep, {two[0].says('desync:')} desyncs")
    return "; ".join(text)


@test("damage-machine")
def _damage_machine():
    text = []
    for case in CASES:
        folder = OUT / "run" / f"pack-{case}"
        shutil.rmtree(folder, ignore_errors=True)
        folder.mkdir(parents=True)
        result = podman("x86_64", ["-e", "ASAN_OPTIONS=detect_leaks=0"], "\n".join([
            "set -e", f"cd /out/run/pack-{case}", "mkdir -p bios work", "cp -r /out/seed/. bios/",
            f"/out/asan/link_test files bios work {case}", f"/out/asan/link_test pack {case} bios work 300 2>&1"]))
        need(result.returncode == 0 and "runtime error" not in result.stdout, result.stdout[-3000:])
        text.append(result.stdout.splitlines()[-1].removeprefix("ok   "))
    return "; ".join(text)


@test("sanitize")
def _sanitize():
    return "; ".join(play(f"sanitize-{c}", c, ("asan", "asan"), frames=2500) for c in CASES)


def run_one(name):
    try:
        text, ok = TESTS[name](), True
    except Failed as e:
        text, ok = str(e), False
    print(f"{'ok  ' if ok else 'FAIL'} {name}: {text}", flush=True)
    return ok


def main():
    global OUT, FRAMES
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--tarball", type=Path)
    parser.add_argument("--out", type=Path, default=REPO / "cache/tmp/link")
    parser.add_argument("--build", action="store_true")
    parser.add_argument("--only", default="")
    parser.add_argument("--frames", type=int, default=FRAMES)
    parser.add_argument("--jobs", type=int, default=2, help="pairs at a time, two processes each")
    args = parser.parse_args()
    OUT, FRAMES = args.out.resolve(), args.frames
    OUT.mkdir(parents=True, exist_ok=True)
    if args.build:
        tarball = args.tarball.resolve()
        for arch, stage in (("x86_64", "sanitize"), ("x86_64", "build"), ("x86_64", "old"), ("aarch64", "build"), ("armv7", "build")):
            print(f"== {arch}: {stage}", flush=True)
            result = podman(arch, ["-v", f"{tarball.parent}:/dist:ro", "-e", f"TARBALL=/dist/{tarball.name}"],
                            f"sh /repo/tests/bluemsx/link_test.sh {stage}")
            if result.returncode:
                sys.exit(result.stdout + result.stderr)
    names = [n for n in TESTS if not args.only or any(w in n for w in args.only.split())]
    with ThreadPoolExecutor(args.jobs) as pool:
        results = list(pool.map(run_one, names))
    print(f"{sum(results)} of {len(results)} passed")
    sys.exit(not all(results))


if __name__ == "__main__":
    main()
