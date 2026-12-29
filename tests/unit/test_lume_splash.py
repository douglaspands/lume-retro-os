"""lume-splash (launcher-adjustments 11.2, D9, P-12): the boot splash, run on the PC with a fake
input and a fake boot against a fake root (--root).

The binary is built static once per session in the x86_64 builder (musl), as lume-bootsel's
tests do. In the fake root a device that is a regular file is a description: dev/kmsg gets
kernel log records appended as the boot goes on, dev/input/event0 gets input_event records (the
R2 presses; event0.held: the codes held when the splash opens), dev/fb0 is the pixel memory
(mode in dev/fb0.mode), dev/dri/card0 the framebuffer id on each CRTC (the launcher draws by
changing it), dev/tty1 receives what the splash writes to the console.
"""

import hashlib
import math
import re
import shutil
import socket
import struct
import subprocess
import threading
import time

import pytest

from lume_tool.container import Container, ensure_builder
from lume_tool.paths import REPO_ROOT, cache_dir
from lume_tool.targets import TARGETS

APORT = REPO_ROOT / "aports/lume-bootsel"
SOURCES = (APORT / "lume-splash.c", APORT / "splash-assets.h")
BTN_TR2, EV_KEY = 0x139, 1
BG, FG, MUTED, ACCENT = 0x14161A, 0xF0F0F0, 0x9AA0AA, 0x4CC2FF
CMDLINE = ("root=PARTUUID=4c554d32-01 rootwait console=ttyS1,115200 loglevel=5 printk.devkmsg=on "
           "fbcon=font:VGA8x16 vt.global_cursor_default=0\n")
FBDEV_ID, LAUNCHER_ID = 41, 57

_BUILD = """
apk add -q linux-headers >/dev/null
cc -std=gnu11 -O2 -Wall -Wextra -Werror -static -I /src -o /out/lume-splash /src/lume-splash.c
"""


@pytest.fixture(scope="session")
def splash_bin():
    if shutil.which("podman") is None:
        pytest.skip("no podman")
    digest = hashlib.sha256(b"".join(p.read_bytes() for p in SOURCES) + _BUILD.encode()).hexdigest()[:16]
    out = cache_dir() / "test-bin" / f"lume-splash-{digest}"
    if not (out / "lume-splash").exists():
        out.mkdir(parents=True, exist_ok=True)
        cmd = Container(image=ensure_builder(TARGETS["vm"]), volumes={APORT: "/src", out: "/out"}).argv(_BUILD)
        r = subprocess.run(cmd, capture_output=True, text=True)
        assert r.returncode == 0, r.stdout + r.stderr
    return out / "lume-splash"


def blend(b, a, alpha):
    out = 0
    for sh in (0, 8, 16):
        cb, ca = (b >> sh) & 0xFF, (a >> sh) & 0xFF
        out |= ((ca * alpha + cb * (255 - alpha) + 127) // 255) << sh
    return out


TRACK = blend(BG, MUTED, 77)


class Boot:
    """A fake boot: the root, the running splash and its messages."""

    def __init__(self, root, binary, cmdline=CMDLINE, mode=(640, 480, 32), fb=True, held=False,
                 settings=None, version=None, step_times=None, verbose=True):
        self.root, self.binary = root, binary
        self.w, self.h, self.bpp = mode
        (root / "proc").mkdir(parents=True)
        (root / "proc/cmdline").write_text(cmdline)
        dev = root / "dev"
        (dev / "input").mkdir(parents=True)
        (dev / "dri").mkdir()
        (dev / "kmsg").write_bytes(b"")
        (dev / "tty1").write_bytes(b"")
        if fb:
            (dev / "fb0").write_bytes(b"\0" * (self.w * self.h * self.bpp // 8))
            (dev / "fb0.mode").write_text(f"{self.w} {self.h} {self.bpp}\n")
        (dev / "input/event0").write_bytes(b"")
        if held:
            (dev / "input/event0.held").write_text("BTN_TR2\n")
        (dev / "dri/card0").write_text(f"{FBDEV_ID}\n")
        if settings is not None:
            (root / "roms/system/lume").mkdir(parents=True, exist_ok=True)
            (root / "roms/system/lume/settings.toml").write_text(settings)
        if step_times is not None:
            (root / "roms/system/lume").mkdir(parents=True, exist_ok=True)
            (root / "roms/system/lume/step-times").write_text(step_times)
        # BOOT/verbose (fast-boot D4): without it the splash only says its errors, and the tests
        # follow it by its messages
        (root / "boot").mkdir()
        if verbose:
            (root / "boot/verbose").write_text("")
        if version is not None:
            (root / "boot/VERSION").write_text(version)
        self.seq, self.usec, self.lines, self.proc = 0, 0, [], None

    def start(self):
        self.proc = subprocess.Popen([str(self.binary), "--root", str(self.root)],
                                     stderr=subprocess.PIPE, text=True)
        threading.Thread(target=self._read, daemon=True).start()
        return self

    def _read(self):
        for line in self.proc.stderr:
            self.lines.append(line.rstrip("\n"))

    def kmsg(self, *texts, level=4, facility=1):
        """Records stamped as the kernel does, in microseconds of CLOCK_MONOTONIC (Python's
        time.monotonic on Linux): the splash measures the steps from these stamps."""
        with open(self.root / "dev/kmsg", "a") as f:
            for t in texts:
                self.seq += 1
                self.usec = max(self.usec + 1, time.monotonic_ns() // 1000)
                f.write(f"{facility * 8 + level},{self.seq},{self.usec},-;{t}\n")
        return self

    def r2(self):
        ev = b"".join(struct.pack("qqHHi", 0, 0, EV_KEY, BTN_TR2, v) for v in (1, 0))
        with open(self.root / "dev/input/event0", "ab") as f:
            f.write(ev)
        return self

    def launcher_draws(self):
        (self.root / "dev/dri/card0").write_text(f"{LAUNCHER_ID}\n")
        return self

    def wait_for(self, pattern, timeout=5.0):
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            if any(re.search(pattern, l) for l in self.lines):
                return self
            time.sleep(0.02)
        raise AssertionError(f"no {pattern!r} in {self.lines}")

    def finish(self, timeout=5.0):
        rc = self.proc.wait(timeout=timeout)
        time.sleep(0.05)
        return rc

    def said(self, pattern):
        return any(re.search(pattern, l) for l in self.lines)

    def tty(self):
        return (self.root / "dev/tty1").read_text(errors="replace")

    def pixel(self, x, y):
        b = (self.root / "dev/fb0").read_bytes()
        if self.bpp == 32:
            o = (y * self.w + x) * 4
            return int.from_bytes(b[o:o + 3], "little")
        o = (y * self.w + x) * 2
        v = int.from_bytes(b[o:o + 2], "little")
        return ((v >> 11) << 19) | (((v >> 5) & 63) << 10) | ((v & 31) << 3)

    def through_root(self):
        """The initramfs steps up to the services."""
        self.kmsg("lume: console: GA36", "lume: searching for boot disk (PARTUUID=4c554d32-01)...")
        self.kmsg("lume: boot disk at /dev/mmcblk0", "lume-bootsel: soc a33")
        self.kmsg("lume: root: ga36/SLOTS (lume, runtime, base; read-only)").wait_for(r"step 2$")
        self.kmsg("lume: ROMS mounted at /storage")
        return self.wait_for(r"step 3$")


@pytest.fixture
def boot(tmp_path, splash_bin):
    made = []

    def make(**kw):
        b = Boot(tmp_path / f"root{len(made)}", splash_bin, **kw)
        made.append(b)
        return b

    yield make
    for b in made:
        if b.proc and b.proc.poll() is None:
            b.proc.kill()
            b.proc.wait()


def bar_at(b, frac):
    """A pixel inside the bar at the fraction `frac` of its width, mid height."""
    return b.pixel(128 + int(384 * frac), 254)


def bar_fill(b):
    """The fraction of the bar fully filled (accent pixels on its middle row)."""
    return sum(b.pixel(128 + x, 254) == ACCENT for x in range(384)) / 384


def ease(x):
    """lume-core's progress::ease."""
    return 0.0 if x <= 0 else 0.95 * (1 - math.exp(-2 * x))


# --- without R2: the splash from the initramfs to the launcher ---------------------------

def test_no_r2_stays_until_the_launcher_draws(boot):
    b = boot(settings='language = "pt"\n').start()
    b.wait_for(r"^lume-splash: drawn \(640x480, 32 bits, step 1\) in \d+ ms, \d+ ms after the start$")
    assert b.said(r"tty1: graphics")
    assert b.pixel(2, 2) == BG and b.pixel(637, 477) == BG
    # the smooth bar (task 16.7): step k of 4 starts at (k-1)/4 and moves towards k/4
    assert bar_at(b, 0.1) == TRACK and bar_at(b, 0.3) == TRACK, "step 1 has just started"
    b.through_root()
    assert b.said(r"step 3$")
    assert bar_at(b, 0.45) == ACCENT and bar_at(b, 0.55) == TRACK, "step 3: from 2/4"
    b.wait_for(r"language pt")
    b.kmsg("lume: frontend started: lume", level=5).wait_for(r"step 4$")
    time.sleep(0.3)
    assert bar_at(b, 0.7) == ACCENT and bar_at(b, 0.99) == TRACK, "4/4 shown, the bar never full"
    assert b.proc.poll() is None, "it waits for the launcher's first picture"
    b.launcher_draws()
    assert b.finish() == 0
    assert b.said(r"the launcher has drawn: done")
    assert not b.said(r"console:")
    # task 16.6: the fbdev picture is left bare, so the kernel never shows the old splash again
    # (end of a power off on the GA36, 2026-12-12)
    assert bar_at(b, 0.1) == BG and bar_at(b, 0.9) == BG and b.pixel(246, 193) == BG
    # the console behind the launcher is empty, and tty1 stays in graphics mode: KD_TEXT under
    # the launcher's DRM master would give the screen back to the fbdev console (GA36, 2026-12-12)
    assert b.tty().endswith("\x1b[2J\x1b[H")
    assert not any(ln.endswith("tty1: text (not a vt)") for ln in b.lines)


def test_the_screen_follows_the_ruler(boot):
    b = boot(settings='language = "en"\n').start().wait_for("drawn")
    b.through_root().wait_for("language en")
    # the wordmark: the accent dot left of "lume", centred on y 193
    assert b.pixel(246, 193) == ACCENT
    row = [b.pixel(x, 193) for x in range(260, 420)]
    assert FG in row or any(p != BG for p in row)
    # the step text (muted) left under the bar and the number (fg) right, at y 269..293
    text = [b.pixel(x, y) for x in range(128, 300) for y in range(270, 293)]
    assert MUTED in text
    num = [b.pixel(x, y) for x in range(482, 512) for y in range(270, 293)]
    assert FG in num
    # the R2 hint at the bottom (y 443..465), nothing below 466
    hint = [b.pixel(x, y) for x in range(270, 370) for y in range(443, 465)]
    assert MUTED in hint
    assert all(b.pixel(x, 470) == BG for x in range(0, 640, 7))


def test_a_bigger_screen_keeps_the_block_centred_and_16_bits_work(boot):
    b = boot(mode=(854, 480, 16)).start().wait_for(r"drawn \(854x480, 16 bits")
    b.through_root()
    # the bar moved right by (854 - 640) / 2 = 107; RGB565 keeps the top bits only
    assert b.pixel(107 + 128 + 40, 254) == ACCENT & 0xF8FCF8
    assert b.pixel(50, 254) == BG & 0xF8FCF8


# --- the smooth bar (task 16.7) ------------------------------------------------------------

def test_the_bar_grows_inside_a_step_at_the_pace_of_the_step(boot):
    b = boot().start().wait_for("drawn")
    t0 = time.monotonic()
    b.kmsg("lume: console: GA36")
    first = bar_fill(b)
    time.sleep(0.9)
    t = time.monotonic()
    now = bar_fill(b)
    # step 1 takes 2.5 s by default: ((1-1) + ease(elapsed / 2.5)) / 4, redrawn every 100 ms
    lo, hi = ease((t - t0 - 0.3) / 2.5) / 4, ease((t - t0 + 0.05) / 2.5) / 4
    assert first < now, (first, now)
    assert lo - 0.01 <= now <= hi + 0.01, (lo, now, hi)
    assert now < 0.25
    assert not b.said(r"step \d$")


def test_the_bar_never_reaches_the_end_of_a_step_early_and_jumps_at_the_next_mark(boot):
    # learned on the card: step 2 takes 0.2 s, step 3 takes 30 s (the defaults: 4.2 and 12.7 s)
    times = "# Lume: learned times\nboot - 2 20\nboot - 3 3000\nload retroarch/snes9x 2 5\nboot - 9 10\n"
    b = boot(settings='language = "en"\n', step_times=times).start().wait_for("drawn")
    b.kmsg("lume: console: GA36", "lume: boot disk at /dev/mmcblk0").wait_for(r"step times 250 20 3000 400 cs$")
    b.kmsg("lume: root: ga36/SLOTS (lume, runtime, base; read-only)").wait_for(r"step 2$")
    time.sleep(1.2)
    # six times its usual time: the bar slows down near 2/4 and stays short of it
    # (with the factory 4.2 s it would be at 0.25 + 0.25 ease(1.2 / 4.2) = 0.35)
    f = bar_fill(b)
    assert 0.46 < f < 0.5, f
    assert bar_at(b, 0.5) == TRACK
    b.kmsg("lume: ROMS mounted at /storage").wait_for(r"step 3$")
    time.sleep(0.25)
    f = bar_fill(b)
    assert 0.495 <= f < 0.52, f
    b.kmsg("lume: frontend started: lume").wait_for(r"step 4$")
    time.sleep(0.25)
    f = bar_fill(b)
    assert 0.745 <= f < 0.8, f


def test_a_learned_time_never_moves_the_bar_back(boot):
    # the card is read in step 1 with a much shorter step 1 than the factory 2.5 s: the bar
    # goes on from where it is, it never shrinks
    b = boot(step_times="boot - 1 2000\n").start().wait_for("drawn")
    b.kmsg("lume: console: GA36")
    time.sleep(1.0)
    before = bar_fill(b)
    b.kmsg("lume: boot disk at /dev/mmcblk0", "lume-bootsel: soc a33").wait_for(r"step times 2000 ")
    time.sleep(0.3)
    assert bar_fill(b) >= before > 0


def test_the_boot_times_are_the_ones_of_steptimes_rs():
    rs = (REPO_ROOT / "lume/lume-core/src/steptimes.rs").read_text()
    boot_rs = [int(v) for v in re.search(r'\("boot", &\[([^\]]*)\]\)', rs).group(1).split(",")]
    c = SOURCES[0].read_text()
    boot_c = [int(v) for v in re.search(r"boot_default_cs\[SA_STEPS\] = \{ ([^}]*) \};", c).group(1).split(",")]
    assert boot_c == boot_rs and len(boot_c) == 4
    # the same curve and limits as progress.rs ease() and steptimes.rs MIN_CS / MAX_CS
    progress = (REPO_ROOT / "lume/lume-core/src/progress.rs").read_text()
    assert "0.95 * (1.0 - (-2.0 * x).exp())" in progress and "0.95 * (1.0 - exp(-2.0 * x))" in c
    lim_rs = re.search(r"MIN_CS: u64 = (\d+);\npub const MAX_CS: u64 = ([\d_]+);", rs).groups()
    lim_c = re.search(r"#define CS_MIN (\d+).*\n#define CS_MAX (\d+)", c).groups()
    assert [int(v.replace("_", "")) for v in lim_rs] == [int(v) for v in lim_c]


# --- the hand-over to the launcher (task 16.9) ----------------------------------------------

def ask_finish(b):
    """What the launcher does before its first frame (lume-ui's ask_splash): connect to the
    splash's abstract socket and write "finish"; the root is appended under --root."""
    s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    s.connect(b"\0" + (b"lume-splash" + str(b.root).encode())[:107])
    s.sendall(b"finish\n")
    return s


def answer(s, timeout=2.0):
    s.settimeout(timeout)
    got = b""
    while not got.endswith(b"\n"):
        part = s.recv(64)
        if not part:
            break
        got += part
    return got


def test_the_launcher_waits_for_the_full_bar(boot):
    b = boot(settings='language = "en"\n').start().wait_for("drawn")
    b.through_root()
    b.kmsg("lume: frontend started: lume", level=5).wait_for(r"step 4$")
    time.sleep(0.2)
    before = bar_fill(b)
    assert 0.74 < before < 0.9 and bar_at(b, 0.99) == TRACK, before
    t0 = time.monotonic()
    s = ask_finish(b)
    # the bar is read all along the run, not at one fixed moment: on a loaded PC that moment comes
    # late. The longest gap between two readings is how late this process was
    seen, late, last = [], 0.0, t0
    while last - t0 < 0.2:
        time.sleep(0.01)
        seen.append(bar_fill(b))
        now = time.monotonic()
        late, last = max(late, now - last), now
    assert seen == sorted(seen), seen
    assert any(before < fill < 0.97 for fill in seen) or late > 0.15, (before, seen, late)
    got = answer(s)
    took = time.monotonic() - t0
    assert got == b"full\n", got
    # the run (0.25 s) and the full bar on the panel (20 ms) before the launcher may draw,
    # never much more: the launcher waits 0.3 s at most
    assert 0.26 <= took < 0.36 + late, (took, late)
    assert bar_at(b, 0.99) == ACCENT and bar_fill(b) > 0.97
    assert b.said(r"finish asked: the bar runs to full") and b.said(r"the bar is full: the launcher may draw")
    assert b.proc.poll() is None, "the splash stays until the launcher's picture"
    b.launcher_draws()
    assert b.finish() == 0
    assert b.said(r"the launcher has drawn: done")


def test_with_the_console_on_the_screen_the_launcher_does_not_wait(boot):
    b = boot().start().wait_for("drawn")
    b.through_root()
    b.r2().wait_for(r"console: R2")
    t0 = time.monotonic()
    got = answer(ask_finish(b))
    assert got == b"none\n" and time.monotonic() - t0 < 0.2, got
    b.wait_for(r"finish asked: nothing on the screen to finish")     # the log is read by a thread


def test_a_splash_that_leaves_closes_the_launchers_wait(boot):
    b = boot().start().wait_for("drawn")
    b.through_root()
    b.kmsg("lume: frontend started: lume", level=5).wait_for(r"step 4$")
    s = ask_finish(b)
    b.wait_for(r"finish asked")
    b.launcher_draws()
    assert b.finish() == 0
    assert answer(s) == b"", "the connection closed: the launcher goes on"


def test_the_hand_over_constants_are_lume_cores():
    c = SOURCES[0].read_text()
    rs = (REPO_ROOT / "lume/lume-core/src/loading.rs").read_text()
    ui = (REPO_ROOT / "lume/lume-ui/src/loading.rs").read_text()
    assert int(re.search(r"pub const FINISH_MS: u64 = (\d+);", rs).group(1)) == int(re.search(r"#define FINISH_MS (\d+)", c).group(1)) == 250
    assert re.search(r"FINISH_FRAME: std::time::Duration = std::time::Duration::from_millis\((\d+)\)", rs).group(1) == re.search(r"#define FINISH_FRAME_MS (\d+)", c).group(1)
    assert re.search(r"FULL_SHOWN: std::time::Duration = std::time::Duration::from_millis\((\d+)\)", rs).group(1) == re.search(r"#define FULL_SHOWN_MS (\d+)", c).group(1)
    assert re.search(r'pub const SPLASH_SOCKET: &str = "([^"]+)";', ui).group(1) == re.search(r'#define SPLASH_SOCKET "([^"]+)"', c).group(1)
    # the same run: straight from where the bar is to full (lume-core finish_fill)
    assert "from + (1.0 - from) * elapsed_ms as f32 / FINISH_MS as f32" in rs
    assert "fin_from + (int)((long)(SA_BAR_W - fin_from) * el / FINISH_MS)" in c


# --- R2 ----------------------------------------------------------------------------------

def test_r2_mid_boot_shows_the_console_and_it_goes_on_until_the_launcher(boot):
    b = boot().start().wait_for("drawn")
    b.through_root()
    b.r2().wait_for(r"console: R2$")
    # tty1 back in text mode (the framebuffer console draws the log) as the console opens
    i = b.lines.index("lume-splash: console: R2")
    assert b.lines[i - 1] == "lume-splash: tty1: text (not a vt)"
    # the log from the beginning is on the console, and the new lines keep coming
    b.kmsg("lume: frontend started: lume")
    b.wait_for(r"step 4$")
    tty = b.tty()
    for line in ("lume: console: GA36", "lume: boot disk at /dev/mmcblk0", "lume: ROMS mounted at /storage",
                 "lume: frontend started: lume"):
        assert line in tty, line
    assert tty.index("console: GA36") < tty.index("boot disk at") < tty.index("ROMS mounted") < tty.index("frontend")
    b.launcher_draws()
    assert b.finish() == 0
    assert b.said(r"the launcher has drawn: done") and "\x1b[2J" not in b.tty()


def test_r2_held_when_the_splash_opens(boot):
    b = boot(held=True).start()
    b.wait_for(r"console: R2 held$")
    assert not b.said(r"^lume-splash: drawn")


def test_r2_with_the_bar_full_still_counts(boot):
    b = boot().start().wait_for("drawn")
    b.through_root().kmsg("lume: frontend started: lume").wait_for(r"step 4$")
    b.r2().wait_for(r"console: R2$")
    b.launcher_draws()
    assert b.finish() == 0


# --- failures ----------------------------------------------------------------------------

def test_a_failed_step_shows_the_console_with_the_error_fixed_at_the_bottom(boot):
    b = boot().start().wait_for("drawn")
    b.through_root()
    b.kmsg("lume: ERROR: lume-savesync failed to start", level=3)
    b.wait_for(r"console: error$").wait_for(r"error line fixed at the bottom")
    tty = b.tty()
    # highlighted in the log, then the scroll region without row 21 and the line on row 21
    assert re.search(r"\x1b\[1;37;41m\[ *\d+\.\d{6}\] lume: ERROR: lume-savesync failed to start\x1b\[K\x1b\[0m\n", tty)
    pin = tty[tty.index("\x1b[1;20r"):]
    assert pin.startswith("\x1b[1;20r\x1b[20;1H\n\x1b7\x1b[21;1H\x1b[1;37;41m[")
    # cut to the 52 columns of the row, as the prototype's line (timestamp included)
    line = re.search(r"\[ *\d+\.\d{6}\] lume: ERROR: lume-savesync failed to start", tty).group(0)
    assert f"\x1b[21;1H\x1b[1;37;41m{line[:52]}\x1b[K\x1b[0m\x1b8" in pin
    # the boot goes on in text until the launcher, the line stays (written once)
    b.kmsg("lume: frontend started: lume").wait_for(r"step 4$")
    b.launcher_draws()
    assert b.finish() == 0
    assert b.tty().count("\x1b[1;20r") == 1


def test_the_pinned_line_fits_one_row(boot):
    b = boot().start().wait_for("drawn")
    b.kmsg("lume: ERROR: " + "x" * 200).wait_for("error line fixed")
    pin = b.tty().split("\x1b[21;1H\x1b[1;37;41m", 1)[1].split("\x1b[K", 1)[0]
    assert len(pin) == 52, "53 columns of the 12x22 console, one left free"


def test_emergency_shell_shows_the_console_without_a_fixed_line(boot):
    b = boot().start().wait_for("drawn")
    b.kmsg("lume: console: GA36", "lume: ERROR: boot disk not found within 10s",
           "lume: opening emergency shell on console")
    b.wait_for(r"console: emergency shell$")
    time.sleep(0.4)
    assert not b.said("error line fixed")
    assert "boot disk not found" in b.tty() and "\x1b[1;20r" not in b.tty()
    assert b.proc.poll() is None, "it keeps showing the kernel lines"


def test_frontend_given_up_shows_the_console(boot):
    b = boot().start().wait_for("drawn")
    b.through_root()
    b.kmsg("lume: frontend started: lume", "lume: frontend stopped after 3 failures in 60s (x)", level=5)
    b.wait_for(r"console: frontend given up$")


def test_the_device_tree_list_takes_the_screen(boot):
    b = boot().start().wait_for("drawn")
    b.kmsg("lume: console: R36S", "lume: boot disk at /dev/mmcblk0", "lume-bootsel: list shown (3 candidate(s))")
    b.wait_for(r"console: device tree list on the screen$")
    # the list is laid out for 80 columns: the 8x16 font again, before the text shows
    i = b.lines.index("lume-splash: tty1: font VGA8x16 (not a vt)")
    assert b.lines[i + 1] == "lume-splash: tty1: text (not a vt)"


def test_no_framebuffer_falls_back_to_the_text_boot(boot):
    b = boot(fb=False).start()
    b.kmsg("lume: console: GA36")
    b.wait_for(r"console: no framebuffer$", timeout=6)
    assert "lume: console: GA36" in b.tty()


def test_a_portrait_or_small_framebuffer_falls_back_at_once(boot):
    b = boot(mode=(480, 640, 32)).start()
    b.wait_for(r"not a screen for the splash").wait_for(r"console: no usable framebuffer$")


def test_the_panel_as_a_kernel_console_keeps_the_old_text_boot(boot):
    b = boot(cmdline="root=PARTUUID=4c554d33-01 rootwait console=ttyS0,115200 console=tty1 loglevel=6\n")
    b.start()
    assert b.finish() == 0
    assert b.said("text boot, no splash")
    assert b.tty() == "" and set((b.root / "dev/fb0").read_bytes()) == {0}


def test_a_stop_signal_gives_the_console_back(boot):
    b = boot().start().wait_for("drawn")
    b.proc.terminate()
    assert b.finish() == 0
    assert b.lines[-2].endswith("tty1: text (not a vt)") and b.said("stopped by signal 15")


# --- the boot log --------------------------------------------------------------------------

def test_the_boot_log_has_the_same_lines_with_and_without_the_splash(boot):
    b = boot().start().wait_for("drawn")
    b.through_root().kmsg("lume: frontend started: lume", level=5).wait_for(r"step 4$")
    before = (b.root / "dev/kmsg").read_bytes()
    b.launcher_draws()
    assert b.finish() == 0
    # the splash never writes the kernel log: its own messages go to stderr only
    assert (b.root / "dev/kmsg").read_bytes() == before
    source = SOURCES[0].read_text()
    assert 'openat(devfd, "kmsg", O_RDONLY' in source and "kmsgfd, " not in source.replace("read(kmsgfd, ", "")


def test_the_console_gets_what_the_kernel_console_printed(boot):
    # levels 0..5 reached the panel before the splash (loglevel=6), info (6) and debug (7) did
    # not; the loglevel=5 of the quiet serial (fast-boot D4) does not take the notices from it
    assert "loglevel=5" in CMDLINE
    b = boot().start().wait_for("drawn")
    b.kmsg("mmc0: new high speed SDXC card", level=6, facility=0)
    b.kmsg("Linux version 6.12", level=5, facility=0)
    b.kmsg("lume: console: GA36").wait_for(r"^lume-splash: drawn")
    time.sleep(0.2)
    tty = b.tty()
    assert "Linux version 6.12" in tty and "lume: console: GA36" in tty
    assert "SDXC" not in tty
    assert re.search(r"^\[ *\d+\.\d{6}\] Linux version 6\.12$", tty, re.M), tty


# --- the quiet serial (fast-boot D4) ---------------------------------------------------------

def wait_tty(b, text, timeout=5.0):
    end = time.monotonic() + timeout
    while text not in b.tty():
        assert time.monotonic() < end, (text, b.tty())
        time.sleep(0.02)


def test_a_failed_root_is_on_the_panel_without_the_verbose_mode(boot):
    b = boot(verbose=False).start()
    b.kmsg("lume: console: GA36", "lume: boot disk at /dev/mmcblk0", level=5)
    b.kmsg("lume: ERROR: failed to mount ga36/SYSTEM", level=3)
    b.kmsg("lume: opening emergency shell on console", level=5)
    wait_tty(b, "opening emergency shell on console")
    assert "\x1b[1;37;41m" in b.tty() and "lume: ERROR: failed to mount ga36/SYSTEM" in b.tty()
    assert "lume: console: GA36" in b.tty(), "the notices too: the panel is not quiet"
    time.sleep(0.3)
    assert b.lines == [], "nothing of its own on the serial"


def test_the_splash_errors_reach_a_quiet_serial(boot):
    b = boot(mode=(480, 640, 32), verbose=False).start()
    b.wait_for(r"not a screen for the splash$")
    time.sleep(0.2)
    assert len(b.lines) == 1


def test_the_verbose_file_counts_once_boot_is_mounted(boot):
    b = boot(verbose=False).start()
    b.kmsg("lume: console: GA36", "lume: boot disk at /dev/mmcblk0", level=5)
    wait_tty(b, "boot disk at")
    assert b.lines == []
    (b.root / "boot/verbose").write_text("")
    b.kmsg("lume: root: ga36/SLOTS (lume, runtime, base; read-only)", level=5).wait_for(r"step 2$")
    # BOOT moves into the new root: the splash still speaks
    (b.root / "boot/verbose").unlink()
    b.kmsg("lume: ROMS mounted at /storage", level=5).wait_for(r"step 3$")


# --- the language of the step text ---------------------------------------------------------

def test_language_from_the_launcher_settings(boot):
    b = boot(settings='[ui]\ntheme = "lume"\nlanguage = "es"\n', version="language: pt\n").start()
    b.wait_for("drawn").kmsg("lume: boot disk at /dev/mmcblk0").wait_for("language es")
    # 16.5: "boot disk at" is no longer a step, but the step 1 text already has its language
    assert not b.said(r"step \d$")


def test_language_of_the_build_without_settings(boot):
    b = boot(version="Lume Retro OS 1\nbuild: x\nlanguage: pt\n").start().wait_for("drawn")
    b.kmsg("lume: boot disk at /dev/mmcblk0")
    time.sleep(0.4)
    assert not b.said("language"), "waits for ROMS while the card is mounted"
    b.kmsg("lume-bootsel: soc a33").wait_for("language pt")


def test_english_without_any_language(boot):
    b = boot().start().wait_for("drawn")
    b.through_root().wait_for("language en")


# --- the two sides of the boot steps -------------------------------------------------------

def test_the_steps_are_the_ones_of_progress_rs():
    rs = (REPO_ROOT / "lume/lume-core/src/progress.rs").read_text()
    marks_rs = re.findall(r'\("([^"]*)", (\d)\)', re.search(r"BOOT_MARKS[^=]*= \[(.*?)\];", rs, re.S).group(1))
    fatal_rs = re.findall(r'"([^"]*)"', re.search(r"BOOT_FATAL[^=]*= \[(.*?)\];", rs, re.S).group(1))
    c = SOURCES[0].read_text()
    marks_c = re.findall(r'\{ "([^"]*)", (\d) \}', re.search(r"marks\[\] = \{(.*?)\};", c, re.S).group(1))
    fatal_c = re.findall(r'"([^"]*)"', re.search(r"fatal_marks\[\] = \{(.*?)\};", c, re.S).group(1))
    assert marks_c == marks_rs and fatal_c == fatal_rs


def test_the_texts_are_the_approved_ones():
    js = (REPO_ROOT / "docs/lume-launcher/prototipo/src/i18n.js").read_text()
    gen = (REPO_ROOT / "lume/lume-menu/src/splash_assets.rs").read_text()
    table = re.search(r"const STEPS: \[\[&str; 4\]; 3\] = \[(.*?)\n\];", gen, re.S).group(1)
    rows = [re.findall(r'"([^"]*)"', r) for r in re.findall(r"\[([^\[\]]*)\]", table)]
    hints = re.findall(r'"([^"]*)"', re.search(r"const HINT: \[&str; 3\] = \[(.*?)\];", gen).group(1))
    assert len(rows) == 3
    for steps, hint in zip(rows, hints):
        # the four steps of a language sit on one line of the dictionary
        line = next(l for l in js.splitlines() if f"ld_b1: '{steps[0]}'" in l)
        for i, s in enumerate(steps, 1):
            assert f"ld_b{i}: '{s}'" in line, s
        assert f"ld_r2: '{hint}'" in js, hint
    # the Spanish hint is the one that differs
    assert hints == ["console", "console", "consola"]


def test_the_aport_builds_and_installs_the_splash():
    apkbuild = (APORT / "APKBUILD").read_text()
    assert "lume-splash.c" in apkbuild and "splash-assets.h" in apkbuild
    assert re.search(r"-static .*-o lume-splash", apkbuild)
    assert '"$d"/lume-splash' in apkbuild
    for name in ("lume-splash.c", "splash-assets.h"):
        digest = hashlib.sha512((APORT / name).read_bytes()).hexdigest()
        assert f"{digest}  {name}" in apkbuild, f"sha512 of {name}"
