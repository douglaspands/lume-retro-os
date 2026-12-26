"""game-integrity-effects 2.4: the value "steady" of the screen effect of four cores. The pictures are
proved in C (tests/flicker, tests/lcd, tests/gpgx, tests/bluemsx); here, what the patches must keep."""

import re

import pytest

from lume_tool import cores_lume as cl

NAME = "lume-steady-transparency.patch"
# aport: number of the patch, folder of the sources, option, definitions in the English file and in the
# translations (None: the same file)
PATCHES = {
    "libretro-mednafen-ngp": ("0004", "", "ngp_lcd_ghosting", None),
    "libretro-mednafen-wswan": ("0004", "", "wswan_lcd_ghosting", "libretro_core_options_intl.h"),
    "libretro-genesis-plus-gx": ("0006", "libretro/", "genesis_plus_gx_lcd_filter", "libretro/libretro_core_options_intl.h"),
    "libretro-bluemsx": ("0009", "", "bluemsx_tv_persistence", None),
}


def _files(aport: str) -> dict[str, str]:
    """The part of the patch of each file, by its name."""
    patch = (cl.APORTS / aport / f"{PATCHES[aport][0]}-{NAME}").read_bytes().decode().replace("\r", "")
    parts = re.split(r"^diff --git a/\S+ b/(\S+)\n", patch, flags=re.M)
    return dict(zip(parts[1::2], parts[2::2]))


def test_the_four_cores_have_the_same_header():
    headers = {_files(a)[f"{PATCHES[a][1]}lume_flicker.h"].split("@@\n", 1)[1] for a in PATCHES}
    assert len(headers) == 1
    header = headers.pop()
    # the rule of the measurement (docs/tuning/screen-effects.md)
    assert re.search(r"^\+#define LUME_FLICKER_TIMES +3\b", header, re.M)
    assert re.search(r"^\+#define LUME_FLICKER_WINDOW +6$", header, re.M)


@pytest.mark.parametrize("aport", PATCHES)
def test_every_build_carries_the_patch(aport):
    builds = [v for v in cl.VARIANTS if v.upstream == aport]
    assert builds and all(f"{PATCHES[aport][0]}-{NAME}" in cl.local_sources(v) for v in builds)


@pytest.mark.parametrize("aport", PATCHES)
def test_a_new_value_that_is_not_the_default(aport):
    """The user looks at the pictures first: no default line changes, no value goes away."""
    files = _files(aport)
    options = "".join(text for name, text in files.items() if "core_options" in name)
    lines = [line for line in options.splitlines() if line[:1] in "+-" and line[:3] not in ("+++", "---")]
    values = [line for line in lines if re.match(r'[+-] +\{ "', line)]
    assert values and all(re.match(r'\+ +\{ "steady", +"[^"]+" \},$', line) for line in values)
    for label in ("Steady Transparency", "Transparência firme", "Transparencia firme"):
        assert any(f'"{label}"' in line for line in values)
        assert any(label in line for line in lines if line not in values)
    # what is left is the text of the option: one line for one line
    texts = [line for line in lines if line not in values]
    assert len([t for t in texts if t[0] == "+"]) == len([t for t in texts if t[0] == "-"])
    assert f'"{PATCHES[aport][2]}"' in "".join(files.values())


def test_the_factory_files_do_not_ask_for_it():
    factory = cl.APORTS / "lume-retroarch-cfg" / "files"
    found = [p for p in factory.rglob("*.opt") if '"steady"' in p.read_text()]
    assert not found
