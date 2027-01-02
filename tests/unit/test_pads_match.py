"""The reading of both ports in a match (tests/device/pads_match.py), without a console."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "device"))
import pads_match as m  # noqa: E402

REST = "7f337f307f3f7f33"
B, X = "6f336f306f3f6f33", "7f337f307b3f7f33"


def reading(one: str, two: str, turn: int = 122) -> bytes:
    return bytes.fromhex(one + two) + turn.to_bytes(2, "big") + b"\0\0" + bytes.fromhex("9292ad9c")


def test_each_port_and_the_turn_are_read():
    assert m.ports(reading(B, REST)) == ({"six", "B"}, {"six"})
    assert m.ports(reading(REST, X)) == ({"six"}, {"six", "X"})
    assert m.turn(reading(REST, REST)) == (122, 0x9292AD9C)


def test_the_order_leaves_out_the_rests_and_what_was_seen_once():
    seen = [reading(REST, REST, 1), reading(B, REST, 2), reading(B, REST, 3), reading(REST, B, 4), reading(REST, REST, 5),
            reading(REST, X, 6), reading(REST, X, 7), reading(REST, X, 8)]
    assert m.order(seen) == [({"B"}, set()), (set(), {"X"})]


def test_the_program_fits_before_the_end_of_its_space():
    rom = m.program()
    assert len(rom) == 0x20000 and rom[0x400 - 2:0x400] == b"\0\0"
