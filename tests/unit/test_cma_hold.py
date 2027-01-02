"""tests/device/cma_hold.c: the brakes, against a display that never refuses. Its first version took a console down."""

import re
import shutil
import subprocess
from pathlib import Path

import pytest

SOURCE = Path(__file__).resolve().parents[1] / "device/cma_hold.c"
pytestmark = pytest.mark.skipif(not shutil.which("cc"), reason="no C compiler")


def run(tmp_path: Path, available_mb: int, cma_mb: int | None, *args: str) -> tuple[int, str]:
    """(MB taken, what stopped it)"""
    info = tmp_path / "meminfo"
    info.write_text(f"MemTotal: 999999 kB\nMemAvailable: {available_mb * 1024} kB\n"
                    + (f"CmaTotal: {cma_mb * 1024} kB\nCmaFree: 1 kB\n" if cma_mb is not None else ""))
    tool = tmp_path / "cma_hold"
    subprocess.run(["cc", "-O2", "-Wall", "-Wextra", "-Werror", "-DFAKE_DISPLAY", f'-DMEMINFO="{info}"', "-o", str(tool), str(SOURCE)], check=True)
    text = subprocess.run([str(tool), *args], check=True, capture_output=True, text=True, timeout=20).stdout
    m = re.search(r"^CAN HAVE (\d+) x (\d+) MB$|^HELD (\d+) MB", text, re.M)
    return int(m[1]) * int(m[2]) if m[1] else int(m[3]), re.search(r"^STOPPED BY (.+)$", text, re.M)[1]


def test_never_more_than_the_contiguous_memory_less_a_margin(tmp_path):
    assert run(tmp_path, 4000, 32, "try", "1") == (28, "limit")
    assert run(tmp_path, 4000, 32, "try", "4") == (28, "limit")
    assert run(tmp_path, 4000, 64, "3", "0") == (57, "limit")       # 60, less the 3 it leaves


def test_never_more_than_the_fixed_limit(tmp_path):
    assert run(tmp_path, 4000, 1024, "try", "1") == (60, "limit")
    assert run(tmp_path, 4000, 1024, "try", "4") == (60, "limit")


def test_stops_while_150_mb_are_still_available(tmp_path):
    assert run(tmp_path, 160, 64, "try", "1") == (10, "little memory")
    assert run(tmp_path, 160, 64, "try", "4") == (8, "little memory")
    assert run(tmp_path, 149, 64, "try", "1") == (0, "little memory")


def test_a_console_that_does_not_say_its_memory_gives_nothing(tmp_path):
    assert run(tmp_path, 4000, None, "try", "1") == (0, "limit")
    assert run(tmp_path, 4000, 2, "0", "0") == (0, "limit")


def test_the_kernel_kills_this_program_first():
    text = SOURCE.read_text()
    main = text.split("int main(", 1)[1]
    assert main.index("if (!killed_first())") < main.index("display()") < main.index("take(fd")
    assert 'write(fd, "1000", 4)' in text
