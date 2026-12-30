"""tests/device/texture_stream.py: the verdict on two runs, and what the driver patch promises."""

import importlib.util
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("texture_stream", ROOT / "tests/device/texture_stream.py")
ts = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ts)

GOOD = "driver: x\ncorner-a 0 nearest 00000000000000aa\ncorner-a 0 linear 00000000000000bb\n"


def test_equal_runs_have_no_problem():
    assert ts.verdict(GOOD, GOOD) == []


def test_a_wrong_picture_is_a_problem_even_when_both_runs_have_it():
    text = GOOD + "WRONG corner-a 0 at 1,2: 0,0,0,0, expected 1,1,1,1\n"
    assert len(ts.verdict(text, text)) == 2


def test_a_different_or_missing_picture_is_a_problem():
    assert ts.verdict(GOOD.replace("bb\n", "bc\n"), GOOD) == ["different picture: corner-a 0 linear"]
    assert ts.verdict(GOOD.splitlines()[1] + "\n", GOOD)
    assert ts.verdict("", "")


def test_the_patch_can_be_turned_off_and_keeps_its_limits():
    text = next((ROOT / "aports/mesa").glob("lume-gpu-0007-*.patch")).read_text()
    assert "Generated-by: LLM" in text and "never send it\nupstream" in text
    code = "\n".join(re.findall(r"^\+(?!\+\+)(.*)", text, re.M))
    for limit in ("LIMA_DEBUG_NO_STREAM", "res->rendered", "many_views_ctx", "last_level != 0", "PIPE_MAP_UNSYNCHRONIZED",
                  "res->modifier_constant = true;"):
        assert limit in code, limit


def test_every_driver_patch_says_an_ai_wrote_it():
    patches = sorted((ROOT / "aports/mesa").glob("lume-gpu-*.patch"))
    assert patches
    for p in patches:
        head = re.split(r"^(?:diff --git|--- a/)", p.read_text(), maxsplit=1, flags=re.M)[0]
        assert "Generated-by: LLM" in head and "Written by an AI" in head, p.name
        if "src/panfrost" in p.read_text() or "drivers/panfrost/" in p.read_text():
            assert "panfrost.rst" in head, p.name
