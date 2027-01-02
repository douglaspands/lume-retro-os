"""The pads and the button profiles (controller-profiles 2.1): what each button of the console does in
every profile, read back from the keys the emulator gets, and the frozen format of those keys."""
import copy
import tomllib

import pytest

from lume_tool import catalog, pads
from lume_tool.paths import REPO_ROOT

CAT = catalog.load()
BY_ID = {s["id"]: s for s in CAT["systems"]}
FROZEN = REPO_ROOT / "tests/fixtures/pad-keys.txt"
WITH_PADS = {"megadrive", "segacd", "sega32x", "saturn", "pcengine", "pcenginecd", "psx", "n64"}

# What each button of RetroArch's pad is in the emulators, read in their sources (controller-profiles
# 1.1), not from the catalog: genesis_plus_gx and picodrive, yabause with patch 0010, parallel_n64
# with alt-map on, pce_fast, pcsx_rearmed
MD = {"y": "A", "b": "B", "a": "C", "l": "X", "x": "Y", "r": "Z"}
SAT = MD | {"l2": "L", "r2": "R"}
N64 = {"b": "A", "y": "B", "a": "C▼", "x": "C▲", "l": "C◀", "r": "C▶", "l2": "Z", "r2": "R", "select": "L"}
PCE = {"a": "I", "b": "II", "y": "III", "x": "IV", "l": "V", "r": "VI", "l2": "mode switch"}
PSX = {"y": "□", "x": "△", "b": "✕", "a": "○", "l": "L1", "r": "R1", "l2": "L2", "r2": "R2"}
CORES = {"genesis_plus_gx_lume": MD, "picodrive_lume": MD, "yabause": SAT, "saturn": SAT,
         "parallel_n64_lume": N64, "mednafen_pce_fast": PCE, "pcsx_rearmed_lume": PSX}

# design.md D5, approved by the user (2027-01-01): Y X B A L1 R1 L2 R2
MD6 = {"fight": "X Y A B Z C - -", "fight_block": "A C X Z Y B - -", "fight_right": "X Y A B - Z - C",
       "place": "A Y B C X Z - -"}
MDS = {"auto": {"place": "A Y B C X Z - -"}, "3btn": {"place": "A - B C - - - -", "action": "B - C A - - - -"},
       "6btn": MD6}
SATS = {"place": "A Y B C X Z L R", "fight": "X Y A B Z C L R", "fight_right": "X Y A B L Z R C",
        "race": "A Y B C L R X Z"}
PCES = {"2btn": {"place": "III IV II I - - - -"},   # X and Y reach the turbo, never the core
        "6btn": {"place": "III V II I IV VI - -", "fight": "IV V III II VI I - -",
                 "fight_right": "IV V III II - VI - I"}}
D5 = {
    "megadrive": MDS, "segacd": MDS, "sega32x": {k: v for k, v in MDS.items() if k != "auto"},
    "saturn": {"digital": SATS, "3d": SATS}, "pcengine": PCES, "pcenginecd": PCES,
    "psx": {p: {"same": "□ △ ✕ ○ L1 R1 L2 R2"} for p in ("digital", "dualshock")},
    "n64": {"standard": {"platform": "B - A - L R Z Z", "fight": "B C◀ A C▼ C▲ C▶ Z R",
                         "shoot_two": "B C▲ A C▼ L R R Z", "shoot": "B C▲ A C▼ C◀ C▶ R Z",
                         "c_front": "C◀ C▲ C▼ C▶ B A Z R"}},
}
EVERY = [(s, e, p, f) for s in CAT["systems"] if "pads" in s for e in sorted(s["pad_wires"])
         for p in s["pads"] for f in p["profiles"]]


def table(keys: pads.Keys) -> dict[str, str]:
    """lume_pad_map as RetroArch's table, from the text alone."""
    out = dict(item.split(":") for item in keys.map.split(","))
    assert len(out) == keys.map.count(",") + 1, "a button named twice"
    return out


def test_the_systems_and_the_order_of_the_choices():
    # the first pad is the factory one (D2), the first profile the one a new pad starts in
    assert {s["id"] for s in CAT["systems"] if "pads" in s} == WITH_PADS
    assert {sid: {p["id"]: [f["id"] for f in p["profiles"]] for p in BY_ID[sid]["pads"]} for sid in D5} == {
        sid: {p: list(f) for p, f in ps.items()} for sid, ps in D5.items()}
    assert [[*D5[s]] for s in D5] == [[p["id"] for p in BY_ID[s]["pads"]] for s in D5]


@pytest.mark.parametrize("system,emulator,pad,profile", EVERY,
                         ids=[f"{s['id']}-{e}-{p['id']}-{f['id']}" for s, e, p, f in EVERY])
def test_each_button_does_what_the_table_says(system, emulator, pad, profile):
    keys = pads.keys(system, emulator, pad["id"], profile["id"])
    t = table(keys)
    core = CORES[emulator]
    got = ["-" if t[b] == "-" else core[t[b]] for b in ("y", "x", "b", "a", "l", "r", "l2", "r2")]
    assert " ".join(got) == D5[system["id"]][pad["id"]][profile["id"]]
    # nothing else of the pad reaches a button the table gave to another one, and every button the
    # profile names arrives
    other = {b: core[b] for b in core if b not in t}
    assert not other
    shown = {v for k, v in profile["map"].items() if k not in pads.STICKS}
    assert shown <= set(got)
    assert set(t) | set(t.values()) <= {*pads.RETROPAD, "-", *(f"{s}_{a}" for s in "lr" for a in pads.AXES)}


@pytest.mark.parametrize("sid", sorted(WITH_PADS))
def test_no_profile_loses_a_button_of_its_pad(sid):
    # the L of the Nintendo 64 is not in three of its profiles, as the user approved them (D5)
    without = {("n64", "fight"): {"L"}, ("n64", "shoot"): {"L"}, ("n64", "c_front"): {"L"}}
    for pad in BY_ID[sid]["pads"]:
        has = {f["id"]: {v for k, v in f["map"].items() if k not in pads.STICKS} for f in pad["profiles"]}
        sticks = {f["id"]: {v for k, v in f["map"].items() if k in pads.STICKS} for f in pad["profiles"]}
        for f, buttons in has.items():
            # the C buttons are on the stick too
            reached = buttons | ({"C◀", "C▲", "C▼", "C▶"} if "C" in sticks[f] else set())
            assert set().union(*has.values()) - reached == without.get((sid, f), set()), f"{pad['id']} {f}"
            assert sticks[f] == set().union(*sticks.values()), f"{pad['id']} {f}"


def test_the_sticks():
    keys = lambda f: table(pads.keys(BY_ID["n64"], "parallel_n64_lume", "standard", f))   # noqa: E731
    swapped = {f"{a}_{x}": f"{b}_{x}" for a, b in ("lr", "rl") for x in pads.AXES}
    assert {k: v for k, v in keys("shoot_two").items() if "_" in k} == swapped
    for f in ("platform", "fight", "shoot", "c_front"):
        assert not any("_" in k for k in keys(f))
    need = {f["id"] for f in BY_ID["n64"]["pads"][0]["profiles"] if f.get("right_stick")}
    assert need == {"platform", "shoot_two"}


def test_what_selects_the_pad():
    def of(sid, emulator, pad):
        k = pads.keys(BY_ID[sid], emulator, pad, BY_ID[sid]["pads"][0]["profiles"][0]["id"])
        return k.types[0], k.options

    gp, pico, pce = "genesis_plus_gx_lume", "picodrive_lume", "mednafen_pce_fast"
    for sid in ("megadrive", "segacd"):
        assert [of(sid, gp, p) for p in ("auto", "3btn", "6btn")] == [(1, ""), (257, ""), (513, "")]
    assert of("sega32x", pico, "6btn") == (1, "picodrive_input1=6 button pad;picodrive_input2=6 button pad")
    assert of("sega32x", pico, "3btn") == (1, "picodrive_input1=3 button pad;picodrive_input2=3 button pad")
    option = "pce_fast_default_joypad_type_p{}={} Buttons"
    for sid in ("pcengine", "pcenginecd"):
        for n in (2, 6):
            assert of(sid, pce, f"{n}btn") == (1, ";".join(option.format(p, n) for p in (1, 2)))
    assert [of("psx", "pcsx_rearmed_lume", p) for p in ("digital", "dualshock")] == [(1, ""), (517, "")]
    for emulator in ("yabause", "saturn"):
        assert [of("saturn", emulator, p) for p in ("digital", "3d")] == [(1, ""), (5, "")]
    assert of("n64", "parallel_n64_lume", "standard") == (1, "parallel-n64-alt-map=enabled")


def test_the_two_consoles_get_the_same_map():
    for s, _, p, f in EVERY:
        assert len({pads.keys(s, e, p["id"], f["id"]).map for e in s["pad_wires"]}) == 1


def test_the_turbo_only_with_two_buttons():
    for s, e, p, f in EVERY:
        assert pads.keys(s, e, p["id"], f["id"]).turbo == (p["id"] == "2btn")
    off = BY_ID["pcengine"] | {"turbo_xy": False}
    k = pads.keys(off, "mednafen_pce_fast", "2btn", "place")
    assert not k.turbo and k.map.startswith("y:-,x:-,")


def frozen_text() -> str:
    out = ""
    for s, e, p, f in EVERY:
        k = pads.keys(s, e, p["id"], f["id"])
        turbo = "turbo" if k.turbo else "no turbo"
        out += "\n".join([f"[{s['id']} {p['id']} {f['id']} {e}] {turbo}", *k.sets()]) + "\n"
    return out


def test_the_keys_are_the_frozen_ones():
    # lume-core reads the same file (pads.rs)
    want = "".join(x for x in FROZEN.read_text().splitlines(keepends=True) if not x.startswith("#"))
    assert frozen_text() == want


def test_the_keys_pass_through_the_configuration_of_one_run():
    # frontends/retroarch writes KEY = "VALUE", splitting at the first =
    for s, e, p, f in EVERY:
        for line in pads.keys(s, e, p["id"], f["id"]).sets():
            key, value = line.split("=", 1)
            assert key in {"lume_pad_map", "lume_pad_type_p1", "lume_pad_type_p2", "lume_core_options"}
            assert value and len(value) < 256 and not set(value) & set('"\n\\$`')


def test_only_the_nintendo_64_sends_keys_with_nothing_chosen():
    assert [sid for sid, s in BY_ID.items() if s.get("pads_always")] == ["n64"]
    for sid in WITH_PADS:
        for emulator in BY_ID[sid]["pad_wires"]:
            got = pads.chosen_keys(BY_ID[sid], emulator, {}, {})
            first = BY_ID[sid]["pads"][0]
            assert got == (pads.keys(BY_ID[sid], emulator, first["id"], first["profiles"][0]["id"]) if sid == "n64" else None)
            pad = BY_ID[sid]["pads"][-1]
            assert pads.chosen_keys(BY_ID[sid], emulator, {"pad": pad["id"]}, {}) == pads.keys(BY_ID[sid], emulator, pad["id"], pad["profiles"][0]["id"])
    assert pads.chosen_keys(BY_ID["nes"], "fceumm_lume", {}, {}) is None
    for system in (BY_ID["n64"] | {"pads_always": False}, {"id": "x", "pads_always": True}):
        assert "pads_always" in pads.errors(system, set(CORES))[0]


def test_the_three_layers():
    md, gp = BY_ID["megadrive"], "genesis_plus_gx_lume"
    of = lambda console, game: tuple(pads.choice(md, gp, console, game))   # noqa: E731
    assert of({}, {}) == of({"aspect": "4:3"}, {}) == ("auto", "place", "catalog")
    six = tomllib.loads(pads.layer_toml("6btn", "fight_right"))
    assert six == {"pad": "6btn", "profile": "fight_right"}
    assert of(six, {}) == ("6btn", "fight_right", "console")
    assert of(six, {"pad": "3btn", "profile": "action"}) == ("3btn", "action", "game")
    # another pad starts in its first profile, also when the one of the console exists in it
    assert of(six, {"pad": "3btn"}) == ("3btn", "place", "game")
    assert of({"pad": "3btn", "profile": "place"}, {"pad": "6btn"}) == ("6btn", "fight", "game")
    assert of(six, {"profile": "fight"}) == ("6btn", "fight", "game")
    # unknown values
    assert of({"pad": "light_gun", "profile": "place"}, {"pad": 6}) == ("auto", "place", "catalog")
    assert of({"pad": "6btn", "profile": "later"}, {"profile": ["x"]}) == ("6btn", "fight", "console")
    assert pads.choice(BY_ID["snes"], "snes9x2005_plus_lume", six, {}) is None
    assert pads.choice(md, "a_core_of_the_card", six, {}) is None
    assert pads.keys(md, gp, "6btn", "race") is pads.keys(md, gp, "x", "place") is pads.keys(md, "x", "auto", "place") is None


def errors_of(sid, change):
    cat = copy.deepcopy(CAT)
    change(next(s for s in cat["systems"] if s["id"] == sid))
    return catalog.validate(cat)


@pytest.mark.parametrize("sid,change,text", [
    ("megadrive", lambda s: s.pop("pad_wires"), "together with pad_wires"),
    ("megadrive", lambda s: s["pad_wires"].pop("picodrive_lume"), "every emulator"),
    ("saturn", lambda s: s["pad_wires"].pop("saturn"), "every emulator"),
    ("megadrive", lambda s: s["pad_wires"]["picodrive_lume"].update(A="b"), "its own button"),
    ("megadrive", lambda s: s["pad_wires"]["picodrive_lume"].update(A="l4"), "its own button"),
    ("megadrive", lambda s: s["pad_wires"]["picodrive_lume"].update(W="l3"), "same original buttons"),
    ("megadrive", lambda s: s["pads"].append(s["pads"][0]), "once"),
    ("megadrive", lambda s: s["pads"][0]["name"].pop("es"), "en, pt and es"),
    ("megadrive", lambda s: s["pads"][0]["use"].pop("picodrive_lume"), "emulators of pad_wires"),
    ("megadrive", lambda s: s["pads"][0]["use"]["picodrive_lume"].update(type=0), "device number"),
    ("megadrive", lambda s: s["pads"][0]["use"]["picodrive_lume"].update(options={"a": "b;c"}), "without ;"),
    ("megadrive", lambda s: s["pads"][0].update(turbo=True), "turbo_xy"),
    ("megadrive", lambda s: s["pads"][0].update(profiles=[]), "non-empty"),
    ("megadrive", lambda s: s["pads"][0]["profiles"][0]["map"].update(a="W"), "not in pad_wires"),
    ("megadrive", lambda s: s["pads"][0]["profiles"][0]["map"].update(start="A"), "map must map"),
    ("n64", lambda s: s["pads"][0]["profiles"][0]["map"].update(rs="A"), "a stick is a stick"),
    ("pcengine", lambda s: s["pads"][0]["profiles"][0]["map"].update(x="I"), "are the turbo"),
])
def test_validator_checks_the_pads(sid, change, text):
    errs = errors_of(sid, change)
    assert errs and all(e.startswith(f"{sid}:") for e in errs) and any(text in e for e in errs), errs
