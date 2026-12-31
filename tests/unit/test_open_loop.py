"""tests/device/crash_note.c and open_loop.py: what is kept of a crash and what is said of it."""

import os
import shutil
import signal
import subprocess
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "device"))

import open_loop  # noqa: E402

PROGRAM = """
#include <signal.h>
int broken(int *p) { return *p; }
int main(int argc, char **argv) { (void)argv; if (argc > 1) raise(SIGSEGV); return broken((int *)0x10); }
"""


@pytest.fixture(scope="module")
def crash(tmp_path_factory):
    if not shutil.which("cc"):
        pytest.skip("no C compiler")
    d = tmp_path_factory.mktemp("crash")
    (d / "p.c").write_text(PROGRAM)
    subprocess.run(["cc", "-O0", "-o", d / "program", d / "p.c"], check=True)
    subprocess.run(["cc", "-O2", "-Wall", "-Wextra", "-Werror", "-shared", "-fPIC", "-o", d / "note.so", open_loop.SOURCE], check=True)

    def run(*args):
        note = d / "note"
        note.unlink(missing_ok=True)
        r = subprocess.run([d / "program", *args], env={**os.environ, "LD_PRELOAD": str(d / "note.so"), "CRASH_NOTE": str(note)}, check=False)
        return r.returncode, note.read_text(), (d / "program").read_bytes()
    return run


def test_a_crash_leaves_a_note_and_ends_as_always(crash):
    code, text, program = crash()
    assert code == -signal.SIGSEGV and text.endswith("end\n")
    note = open_loop.read_note(text)
    assert note["values"]["address"] == 0x10 and note["values"]["thread"] == note["values"]["process"]
    assert Path(open_loop.place(note, note["values"]["pc"])[0]).name == "program"
    assert open_loop.differs(note, "pc", program, "program").startswith("pc: 0 of ")


def test_a_signal_from_outside_also_ends_the_program(crash):
    code, text, _ = crash("raise")
    assert code == -signal.SIGSEGV and text.count("end\n") == 1


def test_code_that_is_not_the_one_of_the_file_is_told(crash):
    _, text, program = crash()
    note = open_loop.read_note(text)
    where = open_loop.place(note, note["values"]["pc"])[1]
    other = bytearray(program)
    other[where] ^= 0xFF
    assert open_loop.differs(note, "pc", bytes(other), "program").startswith("pc: 1 of ")
    assert any("1 of" in x for x in open_loop.report(text, bytes(other), "program"))


def test_code_made_while_running_is_told_apart():
    text = ("signal 0b\naddress 10\nthread 1\nprocess 1\npc 2004\nlr 2008\nsp 3000\nbytes pc 2000 0011223344556677\n"
            "00002000-00003000 rwxp 00000000 00:00 0 \n")
    out = "\n".join(open_loop.report(text, b"", "core.so"))
    assert "memory without a file (rwxp) + 0x4" in out and "77665544" in out and "nothing to compare" in out


@pytest.mark.parametrize("core", ["", "x_libretro.so"])
def test_a_game_of_the_user_runs_as_always(tmp_path, monkeypatch, core):
    work = tmp_path / "work"
    (work / "bin-image").mkdir(parents=True)
    real = work / "bin-image/retroarch"
    real.write_text(open_loop.STUB)
    real.chmod(0o755)
    config = tmp_path / "retroarch.cfg"
    config.write_text('savefile_directory = "/card"\nother = "1"\n')
    for name in ("WORK", "NOTE", "MINE", "USER"):
        monkeypatch.setattr(open_loop, name, getattr(open_loop, name).replace("/run/lume-driver-ab", str(work)))
    text = open_loop.launch_script("image", {"savefile_directory": "/ram"}, core).replace("/run/lume-driver-ab", str(work))
    # the library is not there in this test
    script = work / "start"
    script.write_text(text.replace("export LD_PRELOAD=", "NO_PRELOAD="))
    script.chmod(0o755)

    def start():
        return subprocess.run([script, "--config", config, "-L", "/usr/lib/x_libretro.so", "/roms/a b.chd"], check=True, capture_output=True, text=True).stdout.strip()
    run = f"{work}/core/{core}" if core else "/usr/lib/x_libretro.so"
    (work / "mine").write_text("a b.chd\n")
    assert start() == f"note={work}/crash-note preload= args=--config {config} -L {run} /roms/a b.chd --config {work}/config.cfg"
    assert (work / "config.cfg").read_text() == 'other = "1"\nsavefile_directory = "/ram"\n'
    assert not (work / "mine").exists() and not (work / "user").exists()
    # nobody left the mark, or it is of another game: the user opened it
    for mark in ("", "b.chd", "other.chd", "*"):
        (work / "user").unlink(missing_ok=True)
        if mark:
            (work / "mine").write_text(mark + "\n")
        assert start() == f"note= preload= args=--config {config} -L /usr/lib/x_libretro.so /roms/a b.chd", mark
        assert (work / "user").exists() and not (work / "mine").exists()


def test_only_the_buttons_of_somebody_else_stop_it():
    class Seen:
        def feed(self, data):
            return ["A"] * len(data)

    def touch(sending):
        t = open_loop.Touch(["printf", "xy"], 64)
        t.seen, t.sending = Seen(), sending
        t.run()
        t.stop()
        return t.pressed, t.ended
    assert touch(False) == (2, True) and touch(True) == (0, True)


def test_an_error_of_the_card_is_seen():
    bad = ["[ 9.1] mmc0: Timeout waiting for hardware interrupt.", "[ 9.2] mmcblk0: error -84 transferring data, sector 9",
           "[ 9.3] I/O error, dev mmcblk0, sector 9 op 0x0:(READ)", "[ 9.4] SQUASHFS error: unable to read page"]
    good = ["[ 1.0] mmc0: new high speed SDXC card at address 0001", "[ 1.1] mmcblk0: mmc0:0001 SD 119 GiB",
            "[ 1.2] EXT4-fs (mmcblk0p2): mounted filesystem", "[ 1.3] usb 1-1: error -71"]
    assert open_loop.card_errors("\n".join(bad + good)) == bad


def test_the_console_is_given_back_when_asked(tmp_path, monkeypatch):
    loop = open_loop.Loop.__new__(open_loop.Loop)
    loop.sh = lambda text: ""
    monkeypatch.setattr(open_loop, "STOP", tmp_path / "stop")
    loop.alone()
    (tmp_path / "stop").touch()
    with pytest.raises(open_loop.GiveBack):
        loop.alone()


def test_the_loop_only_opens_and_closes():
    text = Path(open_loop.__file__).read_text()
    assert ".keys(" not in text and "cmd_shot" not in text and "core_pattern" not in text
