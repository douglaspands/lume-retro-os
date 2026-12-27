"""doom-core 1.3 and 2.4: the Lume translation of the PrBoom engine's own texts.

The keys come from the pinned source (the tarball in .cache/distfiles): the BEX string table of
d_deh.c with the English texts of d_englsh.h, and the labels and values of the setup menus of
m_menu.c under the LUME_M_ keys the patch looks up. The translation is aports/libretro-prboom/
language.txt, ZDoom LANGUAGE format, [ptb] and [es]. The patch behaviour itself is tested in C
(tests/prboom/language_test.c, run by tests/prboom/run_language_test.sh in the builder)."""

import hashlib
import math
import re
import tarfile

import pytest

from lume_tool.paths import REPO_ROOT

APORT = REPO_ROOT / "aports/libretro-prboom"
LANGUAGE = APORT / "language.txt"
PATCHES = ["0001-lume-language.patch", "0002-lume-gamepad.patch", "0003-lume-autorun.patch",
           "0004-lume-keyboard-mouse.patch"]
SECTIONS = ("ptb", "es")

# never on screen in a game (startup log) or kept in English on purpose: the letters of the
# power-up cheat hint are the cheat's keys
NOT_TRANSLATED = {"D_DEVSTR", "D_CDROM", "STSTR_BEHOLD"}
# menu values that are numbers, ratios, rates, names or abbreviations: the same in every language
MENU_KEPT = {
    "LUME_M_LV_1", "LUME_M_LV_2", "LUME_M_LV_3", "LUME_M_LV_4", "LUME_M_ADLIB", "LUME_M_SC55",
    "LUME_M_SC88", "LUME_M_FLUIDSYNTH", "LUME_M_LIBRETRO", "LUME_M_ITYTD", "LUME_M_HNTR",
    "LUME_M_HMP", "LUME_M_UV", "LUME_M_NM", "LUME_M_BFG", "LUME_M_SSG", "LUME_M_HUD",
    "LUME_M_BFG_9000", "LUME_M_WAD_1", "LUME_M_WAD_2", "LUME_M_DEH_BEX_1", "LUME_M_DEH_BEX_2",
}


def _commit() -> str:
    return re.search(r'^_commit="(\w+)"$', (APORT / "APKBUILD").read_text(), re.M).group(1)


def _source() -> dict:
    tarball = REPO_ROOT / f".cache/distfiles/libretro-prboom-{_commit()}.tar.gz"
    if not tarball.is_file():
        pytest.skip(f"pinned source not downloaded: {tarball.name}")
    out = {}
    with tarfile.open(tarball) as tar:
        for name in ("src/d_englsh.h", "src/d_deh.c", "src/m_menu.c"):
            member = tar.getmember(f"libretro-prboom-{_commit()}/{name}")
            out[name] = tar.extractfile(member).read().decode("latin-1")
    return out


def _c_strings(expr: str) -> str:
    return "".join(re.findall(r'"((?:[^"\\]|\\.)*)"', expr))


def menu_key(text: str) -> str:
    """The key M_LumeText of the patch derives from an English label."""
    out = "LUME_M_"
    for ch in text:
        if ch.isascii() and ch.isalnum():
            out += ch.upper()
        elif not out.endswith("_"):
            out += "_"
    out = out.rstrip("_")
    return out if len(out) > 7 else ""


def english_texts() -> dict:
    """key -> English text, as the C source writes it (escapes kept)."""
    src = _source()
    englsh = re.sub(r"\\\n", " ", src["src/d_englsh.h"])
    defines = {m.group(1): _c_strings(m.group(2))
               for m in re.finditer(r"^#define\s+(\w+)\s+(\".*)$", englsh, re.M)}
    deh = src["src/d_deh.c"]
    values = {}
    for m in re.finditer(r"const char \*(s_\w+)\s*=\s*([^;]+);", deh):
        expr = m.group(2).strip()
        values[m.group(1)] = _c_strings(expr) if expr.startswith('"') else defines.get(expr, "")
    table = deh[deh.index("static deh_strs deh_strlookup[]"):]
    table = re.sub(r"/\*.*?\*/", "", table[:table.index("};")], flags=re.S)
    texts = {key: values[var] for var, key in re.findall(r"\{&(s_\w+),\s*\"(\w+)\"", table)}
    menu = src["src/m_menu.c"]
    labels = [m.group(1) for m in re.finditer(r'\{\s*"((?:[^"\\]|\\.)*)"\s*,\s*S_', menu)]
    labels += [m.group(1) for m in re.finditer(r'SETUP_MENU(?:_KEY|_TITLE)?\(\s*"((?:[^"\\]|\\.)*)"', menu)]
    # the setup screens' instructions and warnings (M_DrawStringCentered, menu_buffer)
    labels += [m.group(1) for m in re.finditer(r'M_DrawStringCentered\([^;"]*"((?:[^"\\]|\\.)*)"', menu)]
    labels += [m.group(1) for m in re.finditer(r'strcpy\(\s*menu_buffer\s*,\s*"((?:[^"\\]|\\.)*)"', menu)]
    for m in re.finditer(r"static const char \*\w+\[\]\s*=\s*\{([^}]*)\}", menu):
        labels += re.findall(r'"((?:[^"\\]|\\.)*)"', m.group(1))
    for label in labels + ["YES", "NO"]:
        key = menu_key(label)
        if key and key not in texts:
            texts[key] = label
    return texts


def required() -> dict:
    out = {}
    for key, text in english_texts().items():
        if key in NOT_TRANSLATED or key in MENU_KEPT:
            continue
        if key.startswith("LUME_M_") and (not re.search(r"[A-Za-z]", text) or re.fullmatch(r"\d+fps", text)):
            continue
        out[key] = text
    return out


def translations() -> dict:
    """section -> key -> text (escapes kept), parsed like the engine's scanner."""
    text = LANGUAGE.read_text(encoding="utf-8")
    text = re.sub(r"^\s*//.*$", "", text, flags=re.M)
    out, section = {}, None
    for m in re.finditer(r'\[(\w+)\]|(\w+)\s*=\s*((?:"(?:[^"\\]|\\.)*"\s*)+);', text):
        if m.group(1):
            section = m.group(1)
            out.setdefault(section, {})
            continue
        assert section, m.group(2)
        assert m.group(2) not in out[section], (section, m.group(2), "defined twice")
        out[section][m.group(2)] = _c_strings(m.group(3))
    return out


def test_the_file_has_the_two_languages_only():
    assert sorted(translations()) == sorted(SECTIONS)


@pytest.mark.parametrize("section", SECTIONS)
def test_every_shown_text_is_translated_and_nothing_else(section):
    want, got = set(required()), set(translations()[section])
    assert not sorted(want - got), (section, "missing", sorted(want - got))
    assert not sorted(got - want), (section, "unknown keys", sorted(got - want))


@pytest.mark.parametrize("section", SECTIONS)
def test_format_markers_are_the_english_ones(section):
    english = english_texts()
    for key, text in translations()[section].items():
        markers = lambda s: re.findall(r"%[-+ #0]*\d*(?:\.\d+)?[sdiuxXcf%]", s)
        assert markers(text) == markers(english[key]), (section, key)


@pytest.mark.parametrize("section", SECTIONS)
def test_every_character_is_drawable(section):
    # ASCII, or a Latin-1 letter the patch maps to the wad's glyph or its base letter
    for key, text in translations()[section].items():
        for ch in text:
            assert ch.isascii() or " " <= ch <= "ÿ", (section, key, ch)


# the values of the setup items, drawn left-aligned in the narrow right column: on the GA36
# (2026-12-13) "DESACTIVADO" was cut at the screen edge and "DESLIGADO" fit
VALUE_KEYS = {
    "LUME_M_OFF", "LUME_M_COMPACT", "LUME_M_DISTRIBUTED", "LUME_M_NEVER", "LUME_M_ALWAYS",
    "LUME_M_ONLY_IWAD", "LUME_M_UNLIMITED", "LUME_M_NONE", "LUME_M_POINT", "LUME_M_LINEAR",
    "LUME_M_ROUNDED", "LUME_M_JAGGED", "LUME_M_SLOPED", "LUME_M_YES", "LUME_M_NO",
}


@pytest.mark.parametrize("section", SECTIONS)
def test_setting_values_fit_the_value_column(section):
    english = english_texts()
    too_long = [(k, v) for k, v in translations()[section].items()
                if k in VALUE_KEYS and len(v) > max(len(english[k]), 9)]
    assert not too_long, (section, too_long)


def _lines(text: str) -> list[str]:
    return [line for line in text.replace("\\n", "\n").split("\n")]


@pytest.mark.parametrize("section", SECTIONS)
def test_texts_fit_where_the_english_ones_did(section):
    # one line: a menu label (right-aligned at its column, the narrowest column, the key
    # bindings one, holds about 18 characters) at most 6 characters or a quarter longer than
    # the English one, and never under 18; a HUD message, an automap level name or a cast
    # name is a whole 320-pixel line, 38 characters; several lines: each line at most 40
    # characters or 2 longer than the longest English line
    english = english_texts()
    too_long = []
    for key, text in translations()[section].items():
        en_lines = _lines(english[key])
        lines = _lines(text)
        if len(en_lines) == 1 and len(lines) == 1:
            limit = max(len(english[key]) + 6, math.ceil(len(english[key]) * 1.25),
                        18 if key.startswith("LUME_M_") else 38)
        else:
            limit = max(40, max(len(line) for line in en_lines) + 2)
        too_long += [(key, line, len(line), limit) for line in lines if len(line) > limit]
    assert not too_long, (section, too_long)


def test_the_menu_key_rule_is_the_patch_one():
    patch = (APORT / PATCHES[0]).read_text()
    assert 'char key[96] = "LUME_M_";' in patch
    assert menu_key("Always Mlook") == "LUME_M_ALWAYS_MLOOK"
    assert menu_key("Enable Fist/Chainsaw\\n& SG/SSG toggle") == "LUME_M_ENABLE_FIST_CHAINSAW_N_SG_SSG_TOGGLE"
    assert menu_key("4:3") == "LUME_M_4_3"


def test_the_aport_ships_the_patches_and_the_file():
    text = (APORT / "APKBUILD").read_text()
    source = re.search(r'^source="([^"]*)"$', text, re.M).group(1).split()
    assert source[1:] == PATCHES + ["language.txt"]
    sums = dict((n, h) for h, n in re.findall(r"^(\S+)  (\S+)$", text.split('sha512sums="', 1)[1], re.M))
    for name in PATCHES + ["language.txt"]:
        assert hashlib.sha512((APORT / name).read_bytes()).hexdigest() == sums[name], name
    # the path the patch reads is where the package installs the file
    assert '"/usr/share/lume/prboom/language.txt"' in (APORT / PATCHES[0]).read_text()
    assert 'language.txt "$pkgdir"/usr/share/lume/prboom/language.txt' in text
