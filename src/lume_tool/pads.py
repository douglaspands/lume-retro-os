"""The pads of a system and their button profiles (controller-profiles D1 to D5): the rules of the
catalog fields `pads` and `pad_wires`, the chosen pad in the three option layers, and the keys that
the emulator gets. The same as lume-core (pads.rs, options.rs); tests/fixtures/pad-keys.txt freezes
the keys for both. The format is in docs/CATALOG.md, "Controles e perfis de botões".
"""

from __future__ import annotations

import re
from typing import NamedTuple

# The buttons of the console a profile names, with RetroArch's name of each, in the order of the map
DEVICE = {"y": "y", "x": "x", "b": "b", "a": "a", "l1": "l", "r1": "r", "l2": "l2", "r2": "r2"}
STICKS = {"ls": "l", "rs": "r"}
AXES = ("x+", "x-", "y+", "y-")
# What a wire may end in: a button of RetroArch's pad, or a stick
RETROPAD = ("b", "y", "select", "start", "up", "down", "left", "right", "a", "x", "l", "r", "l2", "r2",
            "l3", "r3")
NOWHERE = "-"
LANGS = {"en", "pt", "es"}
_ID = re.compile(r"[a-z0-9_]+")
_OPTION = re.compile(r"[A-Za-z0-9_-]+")


class Choice(NamedTuple):
    pad: str
    profile: str
    source: str   # game, console or catalog (nothing was chosen: see chosen_keys)


class Keys(NamedTuple):
    map: str                  # lume_pad_map
    types: tuple[int, int]    # lume_pad_type_p1, lume_pad_type_p2
    options: str              # lume_core_options; empty = the key is not sent
    turbo: bool               # X and Y stay the turbo of A and B (lume_turbo_xy)

    def sets(self) -> list[str]:
        """The `KEY=VALUE` of `--lume-set`, for RetroArch."""
        out = [f"lume_pad_map={self.map}", f"lume_pad_type_p1={self.types[0]}",
               f"lume_pad_type_p2={self.types[1]}"]
        return out + ([f"lume_core_options={self.options}"] if self.options else [])


def _by_id(items: list[dict], wanted) -> dict | None:
    return next((i for i in items if i["id"] == wanted), None)


def choice(system: dict, emulator: str, console: dict, game: dict) -> Choice | None:
    """The pad and the profile of a game: its own layer, then the console's, then the catalog's first
    ones. None = the system has no pads, or none in this emulator (a core or a native runner)."""
    pads = system.get("pads")
    if not pads or emulator not in system["pad_wires"]:
        return None
    pad, profile, source = pads[0], pads[0]["profiles"][0], "catalog"
    for layer, name in ((console, "console"), (game, "game")):
        if isinstance(layer.get("pad"), str):
            named = _by_id(pads, layer["pad"])
            if named is None:
                continue   # a pad this version does not know: the layer says nothing
            pad = named
            # another pad starts in its first profile
            profile, source = _by_id(pad["profiles"], layer.get("profile")) or pad["profiles"][0], name
        elif own := _by_id(pad["profiles"], layer.get("profile")):
            profile, source = own, name
    return Choice(pad["id"], profile["id"], source)


def layer_toml(pad: str, profile: str) -> str:
    """The two fields of a layer (systems/<id>.toml, or under the game's table in games/<id>.toml)."""
    return f'pad = "{pad}"\nprofile = "{profile}"\n'


def keys(system: dict, emulator: str, pad_id: str, profile_id: str) -> Keys | None:
    """What `emulator` gets for a chosen pad and profile. None = one of them is not in the catalog.
    For what a game gets, with nothing chosen too: chosen_keys."""
    pad = _by_id(system.get("pads", []), pad_id)
    profile = _by_id(pad["profiles"], profile_id) if pad else None
    wires = system.get("pad_wires", {}).get(emulator)
    use = pad["use"].get(emulator) if pad else None
    if profile is None or wires is None or use is None:
        return None
    turbo = bool(pad.get("turbo")) and bool(system.get("turbo_xy"))
    out = []
    for button, own in DEVICE.items():
        target = wires[profile["map"][button]] if button in profile["map"] else NOWHERE
        if turbo and button in ("x", "y"):
            target = own   # the turbo reads them after the map
        out.append((own, target))
    # a button the profiles do not speak of (Select) does not press what it does not show
    out += [(w, NOWHERE) for w in sorted(wires.values()) if w not in STICKS and w not in DEVICE.values()]
    for stick, side in STICKS.items():
        target = wires[profile["map"][stick]] if stick in profile["map"] else stick
        if target != stick:
            out += [(f"{side}_{axis}", f"{STICKS[target]}_{axis}") for axis in AXES]
    options = ";".join(f"{k}={v}" for k, v in sorted(use.get("options", {}).items()))
    return Keys(",".join(f"{a}:{b}" for a, b in out), (use["type"],) * 2, options, turbo)


def chosen_keys(system: dict, emulator: str, console: dict, game: dict) -> Keys | None:
    """What a game sends. None = nothing: no pads here, or nobody chose one and the system is not one of
    `pads_always`, which then get the factory ones."""
    c = choice(system, emulator, console, game)
    if c is None or (c.source == "catalog" and not system.get("pads_always")):
        return None
    return keys(system, emulator, c.pad, c.profile)


def errors(system: dict, emulators: set[str]) -> list[str]:
    """Errors of `pads` and `pad_wires`; `emulators` are all the ones a game of the system may open
    in (cores and native runners, on any console)."""
    sid = system["id"]
    if "pads_always" in system and (system["pads_always"] is not True or "pads" not in system):
        return [f"{sid}: pads_always is true or absent, and only together with pads"]
    if "pads" not in system and "pad_wires" not in system:
        return []
    pads, wires = system.get("pads"), system.get("pad_wires")
    if not isinstance(pads, list) or not pads or not isinstance(wires, dict):
        return [f"{sid}: pads must be a non-empty list, together with pad_wires"]
    if "key_map" in system:
        return [f"{sid}: pads and key_map do not go together"]
    errs = []
    if set(wires) != emulators:
        errs.append(f"{sid}: pad_wires must have every emulator of the system: {sorted(emulators)}")
    for emulator, w in wires.items():
        if (not isinstance(w, dict) or not all(isinstance(v, str) and (v in RETROPAD or v in STICKS)
                                               for v in w.values())
                or len(set(w.values())) != len(w)):
            return [*errs, f"{sid}: pad_wires {emulator} must map each original button to its own "
                    "button or stick of RetroArch's pad"]
    if len({frozenset(w) for w in wires.values()}) > 1:
        errs.append(f"{sid}: pad_wires must name the same original buttons in every emulator")
    known = dict(next(iter(wires.values()), {}))
    seen = set()
    for pad in pads:
        errs += _pad_errors(sid, system, pad, seen, known, set(wires))
    return errs


def _head_errors(where: str, item, fields: set[str], optional: set[str], seen: set) -> list[str]:
    if not isinstance(item, dict) or not fields <= set(item) <= fields | optional:
        return [f"{where}: fields must be {sorted(fields)} and the optional {sorted(optional)}"]
    errs = []
    if not isinstance(item["id"], str) or not _ID.fullmatch(item["id"]) or item["id"] in seen:
        errs.append(f"{where}: id must be [a-z0-9_]+, once")
    seen.add(str(item["id"]))
    name = item["name"]
    if (not isinstance(name, dict) or set(name) != LANGS
            or not all(isinstance(t, str) and t.strip() for t in name.values())):
        errs.append(f"{where}: name must have a text in en, pt and es")
    errs += [f"{where}: {flag} is true or absent" for flag in optional
             if flag in item and item[flag] is not True]
    return errs


def _pad_errors(sid: str, system: dict, pad, seen: set, known: dict, emulators: set[str]) -> list[str]:
    where = f"{sid}: pad {pad.get('id', '?') if isinstance(pad, dict) else '?'}"
    errs = _head_errors(where, pad, {"id", "name", "use", "profiles"}, {"turbo"}, seen)
    if errs:
        return errs
    use = pad["use"]
    if not isinstance(use, dict) or set(use) != emulators:
        errs.append(f"{where}: use must have the emulators of pad_wires")
    else:
        errs += [f"{where}: use {e} must be a type (a device number above 0) and the optional options, "
                 "names to text without ; quotes or line ends"
                 for e, u in use.items() if not _use_ok(u)]
    if "turbo" in pad and "turbo_xy" not in system:
        errs.append(f"{where}: turbo needs turbo_xy in the system")
    if not isinstance(pad["profiles"], list) or not pad["profiles"]:
        return [*errs, f"{where}: profiles must be a non-empty list"]
    ids: set = set()
    for p in pad["profiles"]:
        at = f"{where}: profile {p.get('id', '?') if isinstance(p, dict) else '?'}"
        bad = _head_errors(at, p, {"id", "name", "map"}, {"right_stick"}, ids)
        errs += bad
        if bad:
            continue
        m = p["map"]
        if not isinstance(m, dict) or not m or not set(m) <= {*DEVICE, *STICKS}:
            errs.append(f"{at}: map must map {[*DEVICE, *STICKS]}")
            continue
        for button, original in m.items():
            if not isinstance(original, str) or original not in known:
                errs.append(f"{at}: {button} names {original!r}, which is not in pad_wires")
            elif (button in STICKS) != (known[original] in STICKS):
                errs.append(f"{at}: {button} is {original}: a stick is a stick, a button a button")
        if pad.get("turbo") and set(m) & {"x", "y"}:
            errs.append(f"{at}: x and y are the turbo of this pad")
    return errs


def _use_ok(u) -> bool:
    if not isinstance(u, dict) or not {"type"} <= set(u) <= {"type", "options"}:
        return False
    options = u.get("options", {})
    return (type(u["type"]) is int and u["type"] > 0 and isinstance(options, dict)
            and all(_OPTION.fullmatch(k) and isinstance(v, str) and v
                    and not set(v) & set(';"\n\r') for k, v in options.items()))
