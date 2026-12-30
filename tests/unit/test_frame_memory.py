"""tests/device/frame_memory.py: what it reads from the console."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "device"))

import frame_memory  # noqa: E402


def test_the_last_line_says_which_way_the_frames_took():
    linear = f"[INFO] [KMS] LUME_FRAME_DMABUF: {frame_memory.LINEAR} images (512x512), no glTexSubImage."
    copy = f"[WARN] [KMS] LUME_FRAME_DMABUF: {frame_memory.COPY}."
    assert frame_memory.way([linear]) == "linear"
    assert frame_memory.way([linear, copy]) == "copy"
    assert frame_memory.way(["something else"]) == "not said"


def test_the_words_of_the_log_are_the_ones_of_the_patch():
    root = Path(__file__).resolve().parents[2]
    text = (root / "aports/retroarch/0023-kms-frame-dmabuf.patch").read_text()
    assert frame_memory.LINEAR in text and frame_memory.COPY in text


def test_room_in_small_and_large_pieces():
    assert frame_memory.room("CAN HAVE 40 x 1 MB\nCAN HAVE 7 x 4 MB\n") == (40, 28)


def test_a_black_screen_is_not_a_picture():
    assert frame_memory.light(bytes(300)) == (0.0, 1)
    lit, colours = frame_memory.light(bytes(range(30, 255)) * 2)
    assert lit == 1.0 and colours > 8
