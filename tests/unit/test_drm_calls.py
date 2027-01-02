"""tests/device/drm_calls.py: the counter's table and the start scripts."""
import importlib.util
import struct
import sys
from pathlib import Path

import pytest

DEVICE = Path(__file__).resolve().parents[1] / "device"


@pytest.fixture(scope="module")
def dc():
    sys.path.insert(0, str(DEVICE))
    spec = importlib.util.spec_from_file_location("drm_calls", DEVICE / "drm_calls.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def table(dc, **rows):
    v = [0] * (dc.ROWS * 3)
    for k, row in rows.items():
        i = int(k[1:])
        v[i * 3:i * 3 + 3] = row
    return struct.pack(f"<{len(v)}Q", *v)


def test_calls_per_frame_without_the_price_of_the_measurement(dc):
    price = (1000, 2_000_000, 1_000_000)     # 2 us of wall and 1 us of CPU per measure
    first = table(dc, r67=(10, 100_000, 50_000), r258=price)
    last = table(dc, r67=(30, 340_000, 170_000), r258=price)
    got = dc.per_frame(first, last, 10)
    assert set(got) == {0x43}
    assert got[0x43] == pytest.approx((2.0, 10.0, 20.0))


def test_the_table_has_the_size_the_counter_asks_for(dc):
    source = (DEVICE.parents[1] / "tools/gpu-driver-ab/drmcalls.c").read_text()
    assert "LIMA_WAITED = 255, MMAP, MUNMAP, EMPTY, ROWS" in source
    assert (dc.WAITED, dc.EMPTY, dc.ROWS) == (255, 258, 259)


def test_only_the_counted_run_loads_the_counter(dc):
    assert "LD_PRELOAD" in dc.psp_script("counted") and "LD_PRELOAD" not in dc.psp_script("plain")
    assert "fast.so" in dc.preload("plain+fast") and "drmcalls" not in dc.preload("plain+fast")
    assert dc.preload("plain+lib") == ""
    assert dc.psp_script("plain+pin", mask="6").index("/pin $$ 6\n") < dc.psp_script("plain+pin", mask="6").index("exec ")
    assert "pin" not in dc.preload("plain")
    assert f"XDG_CONFIG_HOME={dc.WORK}/" in dc.psp_script("plain")


def test_a_program_that_is_a_link_is_not_covered(dc):
    """What another bench left (2026-12-31): the end of this one would not find its own mount."""
    c = dc.Calls.__new__(dc.Calls)
    asked = []

    def sh(cmd):
        asked.append(cmd)
        return "/run/ppsspp-builds/PPSSPPSDL.image\n" if cmd.startswith("readlink") else "same\n"
    c.sh = sh
    with pytest.raises(RuntimeError, match="is a link to /run/ppsspp-builds"):
        c.mount("/x", dc.PPSSPP)
    assert not any("mount" in x for x in asked)
    c.sh = lambda cmd: dc.PPSSPP + "\n" if cmd.startswith("readlink") else "same\n"
    c.mount("/x", dc.PPSSPP)
