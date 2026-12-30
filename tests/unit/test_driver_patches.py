"""The driver patches of the project (aports/mesa/lume-gpu-*): what each one must say about itself."""

import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def test_every_driver_patch_says_an_ai_wrote_it():
    patches = sorted((ROOT / "aports/mesa").glob("lume-gpu-*.patch"))
    assert patches
    for p in patches:
        head = re.split(r"^(?:diff --git|--- a/)", p.read_text(), maxsplit=1, flags=re.M)[0]
        assert "Generated-by: LLM" in head and "Written by an AI" in head, p.name
        if "src/panfrost" in p.read_text() or "drivers/panfrost/" in p.read_text():
            assert "panfrost.rst" in head, p.name
