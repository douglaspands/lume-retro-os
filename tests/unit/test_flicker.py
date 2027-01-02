"""game-integrity-effects 2.4 and 2.17: the values "steady" and "ghost" of the screen effect of the cores. The pictures are
proved in C (tests/flicker, tests/lcd, tests/gpgx, tests/bluemsx); here, what the patches must keep."""

import re

import pytest

from lume_tool import cores_lume as cl

NAME = "lume-steady-transparency.patch"
TRAIL = "lume-longer-trail.patch"
# aport: number of the patch, folder of the sources, option, definitions in the English file and in the
# translations (None: the same file)
PATCHES = {
    "libretro-mednafen-ngp": ("0004", "", "ngp_lcd_ghosting", None),
    "libretro-mednafen-wswan": ("0004", "", "wswan_lcd_ghosting", "libretro_core_options_intl.h"),
    "libretro-genesis-plus-gx": ("0006", "libretro/", "genesis_plus_gx_lcd_filter", "libretro/libretro_core_options_intl.h"),
    "libretro-bluemsx": ("0009", "", "bluemsx_tv_persistence", None),
}

# the longer trail: number of its patch
TRAILS = {"libretro-mednafen-ngp": "0006", "libretro-mednafen-wswan": "0005", "libretro-genesis-plus-gx": "0007"}
ALL = [(a, f"{p[0]}-{NAME}", "steady", ("Steady Transparency", "Transparência firme", "Transparencia firme"))
       for a, p in PATCHES.items()]
ALL += [(a, f"{n}-{TRAIL}", "ghost", ("Longer Trail", "Rastro mais longo", "Rastro más largo")) for a, n in TRAILS.items()]


def _files(aport: str, patch: str | None = None) -> dict[str, str]:
    """The part of the patch of each file, by its name."""
    patch = (cl.APORTS / aport / (patch or f"{PATCHES[aport][0]}-{NAME}")).read_bytes().decode().replace("\r", "")
    parts = re.split(r"^diff --git a/\S+ b/(\S+)\n", patch, flags=re.M)
    return dict(zip(parts[1::2], parts[2::2]))


def test_the_four_cores_have_the_same_header():
    headers = {_files(a)[f"{PATCHES[a][1]}lume_flicker.h"].split("@@\n", 1)[1] for a in PATCHES}
    assert len(headers) == 1
    header = headers.pop()
    # the rule of the measurement (docs/tuning/screen-effects.md)
    assert re.search(r"^\+#define LUME_FLICKER_TIMES +3\b", header, re.M)
    assert re.search(r"^\+#define LUME_FLICKER_WINDOW +6$", header, re.M)


def test_the_three_cores_have_the_same_header_of_the_longer_trail():
    headers = {_files(a, f"{n}-{TRAIL}")[f"{PATCHES[a][1]}lume_ghost.h"].split("@@\n", 1)[1] for a, n in TRAILS.items()}
    assert len(headers) == 1
    # the steps of 0.333, 0.333^2, 0.333^3 and 0.333^4, one after the other, in 1/2^24
    parts = [1.0]
    for k in range(1, 5):
        parts = [p * (1 - 0.333**k) for p in parts] + [0.333**k]
    given = re.search(r"lume_ghost_part\[.*\] = \{\n\+ +([\d, ]+)\n", headers.pop())[1].split(", ")
    assert sum(map(int, given)) == 2**24
    assert all(abs(int(g) - p * 2**24) <= 2 for g, p in zip(given, parts, strict=True))


@pytest.mark.parametrize(("aport", "patch"), [p[:2] for p in ALL])
def test_every_build_carries_the_patch(aport, patch):
    builds = [v for v in cl.VARIANTS if v.upstream == aport]
    assert builds and all(patch in cl.local_sources(v) for v in builds)


@pytest.mark.parametrize(("aport", "patch", "value", "labels"), ALL)
def test_a_new_value_that_is_not_the_default_of_the_core(aport, patch, value, labels):
    """The factory files of Lume choose: no default line of the core changes, no value goes away."""
    files = _files(aport, patch)
    options = "".join(text for name, text in files.items() if "core_options" in name)
    lines = [line for line in options.splitlines() if line[:1] in "+-" and line[:3] not in ("+++", "---")]
    values = [line for line in lines if re.match(r'[+-] +\{ "', line)]
    assert values and all(re.match(r'\+ +\{ "' + value + r'", +"[^"]+" \},$', line) for line in values)
    for label in labels:
        assert any(f'"{label}"' in line for line in values)
        assert any(label in line for line in lines if line not in values)
    # what is left is the text of the option: one line for one line
    texts = [line for line in lines if line not in values]
    assert len([t for t in texts if t[0] == "+"]) == len([t for t in texts if t[0] == "-"])
    assert f'"{PATCHES[aport][2]}"' in "".join(files.values())


def test_the_factory_files_ask_for_the_steady_one_on_the_handhelds_and_not_on_the_msx():
    """The user's choice of 2027-01-02, for the three cores that have the value."""
    factory = cl.APORTS / "lume-retroarch-cfg" / "files"
    asked = {line for p in factory.rglob("*.opt") for line in p.read_text().splitlines() if re.search('"(steady|ghost)"', line)}
    assert asked == {f'{PATCHES[a][2]} = "steady"' for a in TRAILS}
