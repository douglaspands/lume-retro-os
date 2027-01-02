"""game-integrity-effects 2.18: the kind of screen of the handhelds in the catalog. The three layers
and what is sent are tested in lume-core (screentype.rs, options.rs)."""

import copy
import re

import pytest

from lume_tool import catalog
from lume_tool import cores_lume as cl

CAT = catalog.load()
SYSTEMS = {s["id"]: s for s in CAT["systems"] if "screen_type" in s}
FACTORY = cl.APORTS / "lume-retroarch-cfg/files/usr/share/lume/factory/retroarch/config"


def test_only_the_handhelds_that_are_not_game_boys():
    assert set(SYSTEMS) == {"gamegear", "wonderswan", "ngp", "ngpc"}
    assert [v["id"] for v in CAT["screen_types"]["values"]] == ["less", "more", "steady"]


@pytest.mark.parametrize("sid", SYSTEMS)
def test_the_first_is_what_the_core_does_alone_and_all_exist(sid):
    for core, options in SYSTEMS[sid]["screen_type"].items():
        name, less = options["less"].split("=")
        package = CAT["cores"][core]["package"]
        patches = "".join(p.read_text(errors="replace") for p in sorted((cl.APORTS / package).glob("*.patch")))
        for option in options.values():
            assert f'{{ "{option.split("=")[1]}",' in patches, option
        if sid == "gamegear":
            assert f'{name} = "{less}"' in (FACTORY / "Genesis Plus GX/Genesis Plus GX.opt").read_text().splitlines()
        else:
            # the default of the option in the patch that made it, and no factory file changes it
            assert re.search(rf'"{name}",(?:(?!\n\+   \}}).)*?\+      "{less}",\n\+   \}},', patches, re.S)
            assert not [p for p in FACTORY.rglob("*.opt") if name in p.read_text()]


def _errors(change) -> list[str]:
    cat = copy.deepcopy(CAT)
    change(cat, next(s for s in cat["systems"] if s["id"] == "ngp"))
    return catalog.validate(cat)


@pytest.mark.parametrize(("change", "message"), [
    (lambda c, s: c["screen_types"].pop("shown"), "screen_types must have shown"),
    (lambda c, s: c["screen_types"].update(shown=1), "screen_types must have shown"),
    (lambda c, s: c["screen_types"].update(values=[]), "screen_types must have shown"),
    (lambda c, s: c["screen_types"]["values"][1].update(id="less"), "once"),
    (lambda c, s: c["screen_types"]["values"][0]["name"].pop("es"), "en, pt and es"),
    (lambda c, s: c.pop("screen_types"), "ngp: screen_type mednafen_ngp_lto_lume must give"),
    (lambda c, s: s.update(screen_type={}), "ngp: screen_type must have every emulator"),
    (lambda c, s: s["screen_type"]["mednafen_ngp_lto_lume"].pop("more"), "must give each of"),
    (lambda c, s: s["screen_type"]["mednafen_ngp_lto_lume"].update(more="other=ghost"), "the same core option"),
    (lambda c, s: s["screen_type"]["mednafen_ngp_lto_lume"].update(more="ngp_lcd_ghosting=a;b=c"), "must give each of"),
    (lambda c, s: s.update(pads=[], pad_wires={}), "ngp: screen_type and pads"),
])
def test_what_the_validator_refuses(change, message):
    assert any(message in e for e in _errors(change))


def test_hiding_it_is_one_flag():
    assert _errors(lambda c, s: c["screen_types"].update(shown=False)) == []
