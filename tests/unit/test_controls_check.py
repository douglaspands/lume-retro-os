"""The pure parts of tests/device/controls_check.py (msx-core 5.5)."""
import io
import sys
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "device"))

import controls_check as cc  # noqa: E402


def test_the_lines_of_the_core_give_the_number_of_buttons():
    lines = ["[bluemsx] keys: table of the card: 3 buttons changed", "[bluemsx] keys: user file: 1 buttons changed",
             "[bluemsx] keys: user file: 0 buttons changed"]
    assert cc.changed_lines(lines) == [1, 0]


def test_repack_keeps_the_bytes_and_changes_the_name_and_the_packing():
    name, packed = cc.repack("/x/some game.rom", b"abc")
    assert name == cc.COPY + ".zip"
    with zipfile.ZipFile(io.BytesIO(packed)) as z:
        assert [z.read(n) for n in z.namelist()] == [b"abc"]
    assert cc.repack("/x/other.zip", packed) == (cc.COPY + ".rom", b"abc")
