"""launcher-adjustments tasks 1.4 and 14.2: the per system Dock colors of the Lume and the
Lume Brands themes (D6, D12)."""

import colorsys
import json
import re
import tomllib

import pytest

from lume_tool.paths import REPO_ROOT

THEME = REPO_ROOT / "aports/lume-launcher-data/files/usr/share/lume/themes/lume/theme.toml"
CATALOG = REPO_ROOT / "aports/lume-games/files/usr/share/lume/systems.json"
TOKENS = ("icon_bg", "icon_fg", "icon_sel_bg", "icon_sel_fg")
MIN_CONTRAST = 3.0


def relative_luminance(hex_color: str) -> float:
    """WCAG 2 relative luminance of an #rrggbb color."""
    channels = [int(hex_color[i:i + 2], 16) / 255 for i in (1, 3, 5)]
    linear = [c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in channels]
    return 0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2]


def contrast_ratio(a: str, b: str) -> float:
    la, lb = sorted((relative_luminance(a), relative_luminance(b)), reverse=True)
    return (la + 0.05) / (lb + 0.05)


def system_tables() -> dict:
    return tomllib.loads(THEME.read_text(encoding="utf-8")).get("systems", {})


def test_contrast_formula_matches_wcag():
    assert contrast_ratio("#ffffff", "#000000") == pytest.approx(21.0)
    assert contrast_ratio("#777777", "#777777") == pytest.approx(1.0)
    # a known WCAG reference pair: #767676 on white is 4.54:1
    assert contrast_ratio("#767676", "#ffffff") == pytest.approx(4.54, abs=0.01)


def test_lume_theme_has_system_colors():
    assert system_tables(), "the Lume theme has no [systems.*] tables"


def test_every_system_exists_in_the_catalog():
    catalog = {s["id"] for s in json.loads(CATALOG.read_text(encoding="utf-8"))["systems"]}
    unknown = sorted(set(system_tables()) - catalog)
    assert not unknown, f"systems not in systems.json: {unknown}"


def catalog_ids() -> set:
    return {s["id"] for s in json.loads(CATALOG.read_text(encoding="utf-8"))["systems"]}


# psp-n64-portmaster task 2.8: a new catalog system cannot be forgotten in a theme. The
# themes with per system colors (lume, lume-marcas) have a table for every catalog system;
# the others (Material, the card template) have none and paint every system with their
# general icon_* tokens, so a new system needs nothing there. The image brings no icon file
# (D7, tests/unit/test_launcher_stage.py): a system with no card logo shows its acronym.
SHARE = THEME.parent.parent.parent
COLORED = {"lume", "lume-marcas"}


def image_themes() -> dict:
    themes = {p.parent.name: p for p in (SHARE / "themes").glob("*/theme.toml")}
    themes.update({p.parent.name: p for p in (SHARE / "theme-template").glob("*/theme.toml")})
    return themes


def test_the_theme_list_is_the_known_one():
    # a new theme must be placed in COLORED or not, on purpose
    assert sorted(image_themes()) == ["_lume-original", "lume", "lume-marcas", "material-dark", "material-light"]


@pytest.mark.parametrize("theme", sorted(image_themes()))
def test_every_catalog_system_is_covered_by_every_theme(theme):
    data = tomllib.loads(image_themes()[theme].read_text(encoding="utf-8"))
    systems = data.get("systems", {})
    if theme in COLORED:
        missing = sorted(catalog_ids() - set(systems))
        assert not missing, (theme, "catalog systems with no [systems.*] table", missing)
    else:
        # general colors only: every system, old or new, gets the same icon_* tokens
        assert not systems, (theme, sorted(systems))


@pytest.mark.parametrize("system", ["n64", "psp", "doom", "msx", "msx2", "colecovision", "wonderswan", "ngp", "ngpc", "tamagotchi", "saturn"])
def test_n64_and_psp_are_in_the_catalog_and_the_colored_themes(system):
    assert system in catalog_ids()
    assert system in system_tables()
    assert system in marcas()["systems"]


@pytest.mark.parametrize("system", sorted(system_tables()))
def test_system_has_the_four_valid_colors(system):
    table = system_tables()[system]
    assert sorted(table) == sorted(TOKENS), system
    for token in TOKENS:
        assert re.fullmatch(r"#[0-9a-fA-F]{6}", table[token]), (system, token, table[token])


@pytest.mark.parametrize("system", sorted(system_tables()))
def test_system_contrast_is_at_least_3_to_1(system):
    table = system_tables()[system]
    normal = contrast_ratio(table["icon_fg"], table["icon_bg"])
    focus = contrast_ratio(table["icon_sel_fg"], table["icon_sel_bg"])
    assert normal >= MIN_CONTRAST, (system, "icon_fg/icon_bg", round(normal, 2))
    assert focus >= MIN_CONTRAST, (system, "icon_sel_fg/icon_sel_bg", round(focus, 2))


def test_every_system_table_names_its_source():
    # each [systems.<id>] header is preceded by a comment block with "source:"
    lines = THEME.read_text(encoding="utf-8").splitlines()
    for i, line in enumerate(lines):
        m = re.fullmatch(r"\[systems\.([a-z0-9_]+)\]", line.strip())
        if not m:
            continue
        j = i - 1
        comment = []
        while j >= 0 and lines[j].startswith("#"):
            comment.append(lines[j])
            j -= 1
        assert any("source:" in c for c in comment), m.group(1)


# launcher-adjustments task 14.2 (D12): the Lume Brands theme (lume-marcas). The tiles are
# the general Lume pair; the symbol carries the brand color of the Lume table, or a tone of
# the same hue derived for 3:1 and named in the comment.
MARCAS = THEME.parent.parent / "lume-marcas/theme.toml"
NO_BRAND = {"arcade", "colecovision", "ports", "saturn", "tamagotchi"}   # Lume palette colors


def marcas() -> dict:
    return tomllib.loads(MARCAS.read_text(encoding="utf-8"))


def marcas_comments() -> dict:
    """The comment block above each [systems.<id>] header of lume-marcas."""
    lines = MARCAS.read_text(encoding="utf-8").splitlines()
    out = {}
    for i, line in enumerate(lines):
        m = re.fullmatch(r"\[systems\.([a-z0-9_]+)\]", line.strip())
        if not m:
            continue
        j, block = i - 1, []
        while j >= 0 and lines[j].startswith("#"):
            block.append(lines[j])
            j -= 1
        out[m.group(1)] = "\n".join(reversed(block))
    return out


def hue(hex_color: str) -> float:
    r, g, b = (int(hex_color[i:i + 2], 16) / 255 for i in (1, 3, 5))
    return colorsys.rgb_to_hls(r, g, b)[0]


def test_lume_marcas_extends_lume_and_has_its_names():
    head = marcas()["theme"]
    assert head["id"] == "lume-marcas"
    assert head["extends"] == "lume"
    assert head["name"] == {"en": "Lume Brands", "pt": "Lume Marcas", "es": "Lume Marcas"}
    assert "tokens" not in marcas(), "every general token comes from Lume"


def test_lume_marcas_overrides_every_lume_system_in_full():
    # per key resolution (D6) would inherit Lume's colored tiles for a missing key
    systems = marcas()["systems"]
    assert sorted(systems) == sorted(system_tables())
    for sid, table in systems.items():
        assert sorted(table) == sorted(TOKENS), sid


@pytest.mark.parametrize("system", sorted(system_tables()))
def test_lume_marcas_tiles_are_the_general_lume_pair(system):
    general = tomllib.loads(THEME.read_text(encoding="utf-8"))["tokens"]
    table = marcas()["systems"][system]
    assert table["icon_bg"].lower() == general["icon_bg"].lower()
    assert table["icon_sel_bg"].lower() == general["icon_sel_bg"].lower()


@pytest.mark.parametrize("system", sorted(system_tables()))
def test_lume_marcas_symbol_contrast_is_at_least_3_to_1(system):
    table = marcas()["systems"][system]
    normal = contrast_ratio(table["icon_fg"], table["icon_bg"])
    focus = contrast_ratio(table["icon_sel_fg"], table["icon_sel_bg"])
    assert normal >= MIN_CONTRAST, (system, "icon_fg/icon_bg", round(normal, 2))
    assert focus >= MIN_CONTRAST, (system, "icon_sel_fg/icon_sel_bg", round(focus, 2))


@pytest.mark.parametrize("system", sorted(set(system_tables()) - NO_BRAND))
def test_lume_marcas_symbol_is_the_brand_color_or_a_named_derived_tone(system):
    brand = system_tables()[system]["icon_bg"].lower()
    table = marcas()["systems"][system]
    comment = marcas_comments()[system]
    assert f"brand: {brand}" in comment, (system, comment)
    for token, verb, where in (("icon_fg", "lightened", "tile"), ("icon_sel_fg", "darkened", "focus")):
        value = table[token].lower()
        if value == brand:
            continue
        note = f"derived: {verb} from {brand} for 3:1 on the Lume {where}"
        assert note in comment, (system, token, value, comment)
        # the same brand hue, only the lightness moved
        assert abs(hue(value) - hue(brand)) < 0.02, (system, token, value, brand)
        # derived only when the brand color itself misses 3:1 there
        assert contrast_ratio(brand, table[token.replace("_fg", "_bg")]) < MIN_CONTRAST, (system, token)


def test_lume_marcas_names_no_logo_file():
    # D7: the image brings no logo; the theme file only points to the card's folder
    assert not re.search(r"\.png|\.svg", MARCAS.read_text(encoding="utf-8"), re.I)
