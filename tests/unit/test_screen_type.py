"""game-integrity-effects 2.18: the kind of screen of the handhelds in the catalog. The three layers
and what is sent are tested in lume-core (screentype.rs, options.rs)."""

import copy

import pytest

from lume_tool import catalog
from lume_tool import cores_lume as cl

CAT = catalog.load()
SYSTEMS = {s["id"]: s for s in CAT["systems"] if "screen_type" in s}
FACTORY = cl.APORTS / "lume-retroarch-cfg/files/usr/share/lume/factory/retroarch/config"


def test_only_the_handhelds_that_are_not_game_boys():
    assert set(SYSTEMS) == {"gamegear", "wonderswan", "ngp", "ngpc"}
    assert {v["id"] for v in CAT["screen_types"]} == {"more", "less", "steady"}


@pytest.mark.parametrize("sid", SYSTEMS)
def test_every_kind_is_a_value_of_the_core(sid):
    for core, options in SYSTEMS[sid]["screen_type"].items():
        patches = "".join(p.read_text(errors="replace") for p in sorted((cl.APORTS / CAT["cores"][core]["package"]).glob("*.patch")))
        for option in options.values():
            assert f'{{ "{option.split("=")[1]}",' in patches, option


# the .opt files change in wt/handheld-blend (the user chose more trail, 2027-01-02): drop the mark with both merged
@pytest.mark.xfail(reason="the factory files still have the value of before", strict=False)
@pytest.mark.parametrize("sid", SYSTEMS)
def test_the_first_kind_is_the_factory_default(sid):
    for options in SYSTEMS[sid]["screen_type"].values():
        name, value = options[CAT["screen_types"][0]["id"]].split("=")
        lines = [line for p in FACTORY.rglob("*.opt") for line in p.read_text().splitlines() if line.startswith(name)]
        assert lines == [f'{name} = "{value}"']


def _errors(change) -> list[str]:
    cat = copy.deepcopy(CAT)
    change(cat, next(s for s in cat["systems"] if s["id"] == "ngp"))
    return catalog.validate(cat)


@pytest.mark.parametrize(("change", "message"), [
    (lambda c, s: c["screen_types"].clear(), "screen_types must be a non-empty list"),
    (lambda c, s: c["screen_types"][1].update(id=c["screen_types"][0]["id"]), "once"),
    (lambda c, s: c["screen_types"][0]["name"].pop("es"), "en, pt and es"),
    (lambda c, s: c.pop("screen_types"), "ngp: screen_type mednafen_ngp_lto_lume must give the first"),
    (lambda c, s: s.update(screen_type={}), "ngp: screen_type must have every emulator"),
    (lambda c, s: s["screen_type"]["mednafen_ngp_lto_lume"].pop(c["screen_types"][0]["id"]), "must give the first of"),
    (lambda c, s: s["screen_type"]["mednafen_ngp_lto_lume"].update(more="other=ghost"), "the same core option"),
    (lambda c, s: s["screen_type"]["mednafen_ngp_lto_lume"].update(more="ngp_lcd_ghosting=a;b=c"), "must give the first of"),
    (lambda c, s: s.update(pads=[], pad_wires={}), "ngp: screen_type and pads"),
])
def test_what_the_validator_refuses(change, message):
    assert any(message in e for e in _errors(change))


def test_a_system_may_have_a_kind_of_its_own_or_one_less():
    def own(c, s):
        c["screen_types"].append({"id": "own", "name": {"en": "Own", "pt": "Own", "es": "Own"}})
        s["screen_type"]["mednafen_ngp_lto_lume"].update(own="ngp_lcd_ghosting=own")
    assert _errors(own) == []
    assert _errors(lambda c, s: s["screen_type"]["mednafen_ngp_lto_lume"].pop(c["screen_types"][-1]["id"])) == []
