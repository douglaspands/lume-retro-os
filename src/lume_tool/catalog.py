"""System catalog (`/usr/share/lume/systems.json`), the launcher runners and their validation.

The schemas are documented in docs/CATALOG.md and docs/LAUNCHER.md.
"""

from __future__ import annotations

import ipaddress
import json
import re
import tomllib
from pathlib import Path

from lume_tool import pads
from lume_tool.paths import REPO_ROOT

CATALOG = REPO_ROOT / "aports/lume-games/files/usr/share/lume/systems.json"
RUNNERS_DIR = REPO_ROOT / "aports/lume-games/files/usr/share/lume/runners.d"
ARCHES = {"x86_64", "aarch64", "armv7"}
_ID = re.compile(r"^[a-z0-9]+$")
_EXT = re.compile(r"^[a-z0-9]+$")
_RUNNER_ID = re.compile(r"^[a-z0-9][a-z0-9_-]*$")
# lume-core runner placeholders (lume-launcher D5); each one stands for one whole argument
PLACEHOLDERS = {"rom", "core", "core_path", "system", "bios_dir", "saves_dir", "states_dir"}
_PLACEHOLDER = re.compile(r"\{([^{}]*)\}")
RUNNER_KINDS = {"libretro", "native"}
QUIT_POLICIES = {"retroarch-cmd", "sigterm"}
# lume-hud-actions D3 (lume-core runner.rs: ACTIONS, SIGNALS, OVERLAYS)
RUNNER_FIELDS = {"id", "kind", "exec", "quit", "timeout", "overlay", "actions", "env"}
_ENV_NAME = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")
RUNNER_ACTIONS = ("pause", "app_menu", "reset", "save_state", "load_state", "screenshot")
RUNNER_SIGNALS = {"SIGHUP", "SIGINT", "SIGQUIT", "SIGUSR1", "SIGUSR2", "SIGTERM", "SIGSTOP",
                  "SIGCONT", "SIGTSTP"}
OVERLAYS = {"retroarch"}
# The libretro runner the core fields (core, core_by_arch, alt_cores) expand to
LIBRETRO_RUNNER = "retroarch"
# System fields that may be absent: scan_depth (default 8) and screen_aspect (absent = square
# pixels; "4:3" on the TV consoles, used to draw the save state pictures)
OPTIONAL_SYSTEM_FIELDS = {"scan_depth", "screen_aspect", "smooth", "key_map", "needs_clock",
                          "emulators_by_arch", "turbo_xy", "border", "smooth_min_size", "chip_cores",
                          "pads", "pad_wires", "pads_always", "screen_type"}
# the chips a cartridge declares that lume-core knows (cartchip.rs)
CHIPS = {"svp"}
# the picture smoothing of a system (picture-smoothing D5); absent = off
SMOOTH_VALUES = ("off", "soft")
# the keys that the Controls screen of the Lume menu offers (msx-core 5.3); absent = no screen
KEY_MAPS = ("msx", "colecovision")
# A `bios` item of a system: any one of its `files` satisfies it. Optional (msx-core D5, D6):
# `extensions`, the game types that need it (the launcher checks before opening them; without it
# nothing is checked), and `set`, for alternative groups: the items of one set are needed
# together, one complete set is enough (MSX2+, MSX2 or MSX); items without `set` are all needed.
BIOS_FIELDS = {"files", "required", "note"}
BIOS_OPTIONAL = {"extensions", "set"}
# Archive extensions: not a game type (lume-core catalog.rs ARCHIVES)
ARCHIVES = {"zip", "7z"}
# a core option of `screen_type`, as `lume_core_options` takes it
_CORE_OPTION = re.compile(r'[A-Za-z0-9_-]+=[^;"\n\r]+')
_BORDER = re.compile(r"[a-z0-9]+\Z")
_ASPECT = re.compile(r"^([0-9]{1,3}):([0-9]{1,3})$")
# Link modes of a core (lume-link D5): `link` in a core entry, a list of modes
LINK_HOWS = {"input", "netpacket", "core_options"}
# Link modes of a native runner (lume-link 13.2): `runner_links` at the top of the catalog, by
# runner id; `game` = the game itself plays over the network, Lume only tells it the role and the
# address (LUME_LINK_ROLE, LUME_LINK_SERVER, LUME_LINK_NAME). The runner id stands for the core.
RUNNER_LINK_HOWS = {"game"}
# what must be equal on every console: the core version (always), the game (input sync) and the
# CPU architecture (a core whose state or timing differs between armv7 and aarch64)
LINK_SAME = {"core_version", "game", "arch"}
LINK_FIELDS = {"id", "max", "how", "same"}
LINK_OPTIONAL = {"systems", "retroarch", "core_options", "content", "bios", "paused",
                 "game_id", "bios_same", "options_same"}
# A lockstep of the whole machine (neogeo-pocket-core 4.4, MSX and ColecoVision) asks more to be
# equal, told in the invitation: `game_id` = "content" compares the game's bytes and not the code
# of its header; `bios_same` maps a system to the BIOS files that must be equal (or missing) on
# every console; `options_same` maps the core options that change the machine to the value an
# options file without them means.
LINK_GAME_ID = {"content"}
# `paused`: systems of the mode whose match is paused, kept in the catalog and offered nowhere (a
# match that does not reach full speed yet, lume-link 11.11)
# Who needs the game (lume-link P-150): `all` (the default: every console opens its own game) or
# `host` (only the console that hosts has it; the others open the core with no content and get
# the program over the link, the GBA single-pak start). A `host` mode is `netpacket` and never
# asks for the same game; its `bios` lists the files of the BIOS folder a console without the game
# needs (the GBA BIOS: the free one built into gpsp has no multiboot).
LINK_CONTENT = {"all", "host"}
_BIOS_FILE = re.compile(r"^[A-Za-z0-9_][A-Za-z0-9._+-]{0,63}$")
_LINK_ID = re.compile(r"^[A-Za-z0-9._+-]{1,64}$")  # lume-core link.rs is_id
_CFG_KEY = re.compile(r"^[a-z0-9_]+$")
# A `core_options` mode (the core's own link) sets core options per role of the match: the
# center runs the server, every member connects to it
LINK_ROLES = ("center", "member")
# What a core option value of a link mode may name: the server's IPv4 address, dotted, or one
# digit of it written as four 3-digit octets (gambatte takes the address in 12 one-digit options)
_LINK_PLACEHOLDER = re.compile(r"\{([^{}]*)\}")
LINK_PLACEHOLDERS = {"server_ip"} | {f"server_ip_digit_{n}" for n in range(1, 13)}


def _valid_aspect(value) -> bool:
    m = _ASPECT.match(value) if isinstance(value, str) else None
    return bool(m) and all(1 <= int(g) <= 100 for g in m.groups())


def load(path: Path = CATALOG) -> dict:
    return json.loads(path.read_text())


def load_runners(directory: Path = RUNNERS_DIR) -> dict[str, dict]:
    """The runners of a runners.d folder by id (`[runner]` table of each .toml)."""
    runners = {}
    for f in sorted(directory.glob("*.toml")):
        r = tomllib.loads(f.read_text()).get("runner", {})
        runners[r.get("id", f.stem)] = r
    return runners


def validate_runner(r: dict) -> list[str]:
    """Errors of one runner, the same rules lume-core applies to the card's runners."""
    rid = r.get("id", "?")
    errs = []
    if not isinstance(r.get("id"), str) or not _RUNNER_ID.match(r["id"]):
        errs.append(f"runner {rid}: id must be [a-z0-9_-]+")
    if r.get("kind") not in RUNNER_KINDS:
        errs.append(f"runner {rid}: kind must be one of {sorted(RUNNER_KINDS)}")
    if r.get("quit") not in QUIT_POLICIES:
        errs.append(f"runner {rid}: quit must be one of {sorted(QUIT_POLICIES)}")
    timeout = r.get("timeout")
    if not isinstance(timeout, int) or isinstance(timeout, bool) or not 1 <= timeout <= 30:
        errs.append(f"runner {rid}: timeout must be 1 to 30 seconds")
    exe = r.get("exec")
    if not isinstance(exe, list) or not exe or not all(isinstance(a, str) and a for a in exe):
        errs.append(f"runner {rid}: exec must be a non-empty list of arguments")
        return errs
    if not exe[0].startswith("/"):
        errs.append(f"runner {rid}: exec[0] must be an absolute path")
    for arg in exe:
        for name in _PLACEHOLDER.findall(arg):
            if name not in PLACEHOLDERS:
                errs.append(f"runner {rid}: unknown placeholder {{{name}}}")
        if _PLACEHOLDER.search(arg) and _PLACEHOLDER.fullmatch(arg) is None:
            errs.append(f"runner {rid}: a placeholder must be a whole argument ({arg!r})")
    if r.get("kind") == "libretro" and "{core_path}" not in exe and "{core}" not in exe:
        errs.append(f"runner {rid}: a libretro runner needs {{core_path}} or {{core}}")
    if "overlay" in r and r["overlay"] not in OVERLAYS:
        errs.append(f"runner {rid}: unknown overlay {r['overlay']!r} (only \"retroarch\")")
    actions = r.get("actions", {})
    if not isinstance(actions, dict):
        errs.append(f"runner {rid}: actions must be a table")
        actions = {}
    for name, value in actions.items():
        if name not in RUNNER_ACTIONS:
            errs.append(f"runner {rid}: unknown action {name!r}")
        elif err := action_error(name, value):
            errs.append(f"runner {rid}: {err}")
    env = r.get("env", {})
    if not isinstance(env, dict):
        errs.append(f"runner {rid}: env must be a table")
        env = {}
    for name, value in env.items():
        if not _ENV_NAME.fullmatch(name):
            errs.append(f"runner {rid}: env name {name!r} must be [A-Za-z_][A-Za-z0-9_]*")
        if not isinstance(value, str) or "\0" in value:
            errs.append(f"runner {rid}: env {name} must be text without NUL")
    unknown = set(r) - RUNNER_FIELDS
    if unknown:
        errs.append(f"runner {rid}: unknown field(s) {sorted(unknown)}")
    return errs


def action_error(name: str, value) -> str | None:
    """Why one action of [runner.actions] is refused (lume-core ActionForm::parse), or None."""
    bad = f"action {name} = {value!r}"
    if not isinstance(value, str):
        return f"{bad}: must be text"
    if value == "retroarch-pause":
        return None if name == "pause" else f"{bad}: retroarch-pause is only for pause"
    expected = f"{bad}: expected retroarch-cmd:<CMD>, key:<KEY_*>, pad:<BTN_*> or signal:<NAME>"
    form, sep, arg = value.partition(":")
    if not sep:
        return expected
    if form == "retroarch-cmd":
        ok = re.fullmatch(r"[A-Z0-9_]+( [A-Za-z0-9_ ]*)?", arg) is not None
        return None if ok else f"{bad}: the command must be an upper-case RetroArch command"
    if form == "key":
        return None if re.fullmatch(r"KEY_[A-Z0-9_]+", arg) else f"{bad}: the key must be a KEY_ code"
    if form == "pad":
        # a button of the ArkOS persona, by the board's code (psp-n64-portmaster D9)
        return None if re.fullmatch(r"BTN_[A-Z0-9_]+", arg) else f"{bad}: the button must be a BTN_ code"
    if form == "signal":
        return None if arg in RUNNER_SIGNALS else f"{bad}: unknown signal"
    return expected


def validate(cat: dict, runners: dict[str, dict] | None = None) -> list[str]:
    """Schema errors (empty if the catalog is valid).

    `runners` are the image runners (default: aports/lume-games/files/usr/share/lume/runners.d); every
    runner a system cites must be there and be valid.
    """
    runners = load_runners() if runners is None else runners
    errs: list[str] = []
    for r in runners.values():
        errs += validate_runner(r)
    if cat.get("schema") != 3:
        errs.append("schema must be 3")
    cores = cat.get("cores")
    if not isinstance(cores, dict) or not cores:
        errs.append("cores must be a non-empty object")
        cores = {}
    for name, c in cores.items():
        if set(c) - {"link"} != {"package", "file"}:
            errs.append(f"core {name}: fields must be package, file and the optional link")
        elif c["file"] != f"{name}_libretro.so":
            errs.append(f"core {name}: file must be {name}_libretro.so")
    systems = cat.get("systems")
    if not isinstance(systems, list) or not systems:
        return errs + ["systems must be a non-empty list"]
    kinds, more = _screen_types_errors(cat.get("screen_types"))
    errs += more
    seen_ids, seen_names = set(), set()
    required = {"id", "name", "abbr", "extensions", "core", "core_by_arch", "alt_cores",
                "emulators", "bios", "romset"}
    for s in systems:
        sid = s.get("id", "?")
        if set(s) - OPTIONAL_SYSTEM_FIELDS != required:
            errs.append(f"{sid}: invalid fields {sorted((set(s) - OPTIONAL_SYSTEM_FIELDS) ^ required)}")
            continue
        depth = s.get("scan_depth", 8)
        if not isinstance(depth, int) or isinstance(depth, bool) or not 0 <= depth <= 8:
            errs.append(f"{sid}: scan_depth must be an integer from 0 to 8")
        if "screen_aspect" in s and not _valid_aspect(s["screen_aspect"]):
            errs.append(f"{sid}: screen_aspect must be \"W:H\" with W and H from 1 to 100")
        if "smooth" in s and s["smooth"] not in SMOOTH_VALUES:
            errs.append(f"{sid}: smooth must be one of {', '.join(SMOOTH_VALUES)}")
        # smooth only for a game file of this many bytes or more (the Tamagotchi: the colour models)
        if "smooth_min_size" in s and (type(s["smooth_min_size"]) is not int or s["smooth_min_size"] <= 0
                                       or s.get("smooth") != "soft"):
            errs.append(f"{sid}: smooth_min_size is a number of bytes above 0, together with smooth soft")
        if "needs_clock" in s and s["needs_clock"] is not True:
            errs.append(f"{sid}: needs_clock is true or absent")
        # X and Y are the turbo of A and B: a pad with two buttons on the front, whose X and Y
        # have no other use (the MSX and the ColecoVision have keys there)
        if "border" in s and not (isinstance(s["border"], str) and _BORDER.match(s["border"])):
            errs.append(f"{sid}: border must be the name of an art of borders/ (a-z, 0-9)")
        if "turbo_xy" in s and (s["turbo_xy"] is not True or "key_map" in s):
            errs.append(f"{sid}: turbo_xy is true or absent, and not together with key_map")
        if "key_map" in s and s["key_map"] not in KEY_MAPS:
            errs.append(f"{sid}: key_map must be one of {', '.join(KEY_MAPS)}")
        if not _ID.match(sid):
            errs.append(f"{sid}: id must be [a-z0-9]+")
        if sid in seen_ids or s["name"] in seen_names:
            errs.append(f"{sid}: repeated id or name")
        seen_ids.add(sid)
        seen_names.add(s["name"])
        if "/" in s["name"]:
            errs.append(f"{sid}: name cannot have '/' (it becomes an .lpl file name)")
        abbr = s["abbr"]
        if not isinstance(abbr, str) or not 1 <= len(abbr) <= 5 or abbr != abbr.strip():
            errs.append(f"{sid}: abbr must be 1 to 5 characters")
        exts = s["extensions"]
        if not exts or not all(isinstance(e, str) and _EXT.match(e) for e in exts):
            errs.append(f"{sid}: extensions must be lowercase, without a dot")
        if s["core"] is None:
            if s["alt_cores"]:
                errs.append(f"{sid}: a system without core cannot have alt_cores")
            # emulators_by_arch, even empty, marks a system offered console by console
            if not s["emulators"] and not s["core_by_arch"] and "emulators_by_arch" not in s:
                errs.append(f"{sid}: a system without core needs emulators")
        for core in sorted(core_refs(s)):
            if core not in cores:
                errs.append(f"{sid}: core {core} is not in cores")
        if not set(s["core_by_arch"]) <= ARCHES:
            errs.append(f"{sid}: unknown architecture in core_by_arch")
        if "chip_cores" in s:
            errs += _chip_errors(sid, s, cores)
        errs += _validate_emulators(sid, s["emulators"], runners, cores)
        by_arch = s.get("emulators_by_arch", {})
        if not isinstance(by_arch, dict) or not set(by_arch) <= ARCHES:
            errs.append(f"{sid}: emulators_by_arch must map architectures to emulators")
        else:
            for listed in by_arch.values():
                errs += _validate_emulators(sid, listed, runners, cores)
                if listed == []:
                    errs.append(f"{sid}: emulators_by_arch leaves out an architecture with none")
        errs += pads.errors(s, _opens_in(s))
        if "screen_type" in s:
            errs += _screen_type_errors(sid, s, kinds)
        for b in s["bios"]:
            errs += _bios_errors(sid, b, s["extensions"])
        romset = s["romset"]
        if romset is not None and (not isinstance(romset, str) or not romset.strip()):
            errs.append(f"{sid}: romset must be null or a non-empty text")
        elif romset is not None and s["core_by_arch"]:
            # Single card: one arcade romset folder serves every console, and a romset only
            # works on the core version it was built for.
            errs.append(f"{sid}: arcade system (romset) cannot have core_by_arch")
    if any(s.get("core") for s in systems if isinstance(s, dict)) and LIBRETRO_RUNNER not in runners:
        errs.append(f"runner {LIBRETRO_RUNNER} is missing (systems with core use it)")
    for name, c in cores.items():
        if isinstance(c, dict) and "link" in c:
            users = {s["id"] for s in systems
                     if isinstance(s, dict) and {"id", "core", "core_by_arch", "alt_cores"} <= set(s)
                     and name in core_refs(s)}
            errs += link_errors(name, c["link"], users)
    errs += _runner_links_errors(cat.get("runner_links", {}), systems, runners, cores)
    return errs


def _screen_types_errors(types) -> tuple[list[str], list[str]]:
    """The ids of `screen_types` (the kinds of screen of a handheld, the factory one first; lume-core
    screentype.rs) and its errors. `shown` = false takes the choice away in every system."""
    if types is None:
        return [], []
    values = types.get("values") if isinstance(types, dict) else None
    if not isinstance(values, list) or not values or set(types) != {"shown", "values"} or type(types["shown"]) is not bool:
        return [], ["screen_types must have shown (true or false) and a non-empty list of values"]
    seen: set = set()
    errs = [e for v in values for e in pads.head_errors("screen_types", v, {"id", "name"}, set(), seen)]
    return ([] if errs else [v["id"] for v in values]), errs


def _screen_type_errors(sid: str, s: dict, kinds: list[str]) -> list[str]:
    """Errors of `screen_type`: emulator -> kind of screen -> the core option, `name=value`."""
    by_emulator = s["screen_type"]
    if "pads" in s:
        return [f"{sid}: screen_type and pads do not go together: each is the whole lume_core_options"]
    if not isinstance(by_emulator, dict) or set(by_emulator) != _opens_in(s):
        return [f"{sid}: screen_type must have every emulator of the system: {sorted(_opens_in(s))}"]
    errs = []
    for emulator, options in by_emulator.items():
        if (not isinstance(options, dict) or not kinds or set(options) != set(kinds)
                or not all(isinstance(o, str) and _CORE_OPTION.fullmatch(o) for o in options.values())
                or len({o.split("=")[0] for o in options.values()}) != 1):
            errs.append(f"{sid}: screen_type {emulator} must give each of screen_types one value of the same core option, "
                        "as name=value")
    return errs


def _chip_errors(sid: str, s: dict, cores: dict) -> list[str]:
    """Errors of `chip_cores`: chip -> architecture -> the default core of its cartridges."""
    chips = s["chip_cores"]
    if not isinstance(chips, dict) or not chips or not set(chips) <= CHIPS or s["romset"] is not None:
        return [f"{sid}: chip_cores must map chips ({', '.join(sorted(CHIPS))}) to cores, outside the arcade"]
    errs = []
    for chip, by_arch in chips.items():
        if not isinstance(by_arch, dict) or not by_arch or not set(by_arch) <= ARCHES:
            errs.append(f"{sid}: chip_cores {chip} must map architectures to cores")
            continue
        errs += [f"{sid}: chip_cores {chip}: core {core} is not in cores"
                 for core in by_arch.values() if core not in cores]
    return errs


def _bios_errors(sid: str, b: dict, extensions: list) -> list[str]:
    """Errors of one `bios` item of a system (see BIOS_FIELDS)."""
    if not BIOS_FIELDS <= set(b) <= BIOS_FIELDS | BIOS_OPTIONAL or not b["files"]:
        return [f"{sid}: malformed bios"]
    errs = []
    if "extensions" in b:
        exts = b["extensions"]
        if (not isinstance(exts, list) or not exts or not all(isinstance(e, str) for e in exts)
                or len(set(exts)) != len(exts) or not set(exts) <= set(extensions) - ARCHIVES):
            errs.append(f"{sid}: bios extensions must be a list of game types of the system "
                        "(never an archive: the type is that of the file inside)")
    if "set" in b and (not isinstance(b["set"], str) or not b["set"].strip() or "extensions" not in b):
        errs.append(f"{sid}: bios set must be a name, on an item with extensions")
    return errs


def _opens_in(system: dict) -> set[str]:
    """Every emulator a game of the system may open in, on any console: cores, also the ones of a
    chip, and native runners by their id."""
    chips = system.get("chip_cores")
    by_chip = [v for v in chips.values() if isinstance(v, dict)] if isinstance(chips, dict) else []
    return (core_refs(system) | {core for v in by_chip for core in v.values()}
            | {e["runner"] for e in _listed(system) if isinstance(e, dict) and "runner" in e})


def _listed(system: dict) -> list:
    """Every entry of `emulators` and `emulators_by_arch`; a malformed field adds none."""
    by_arch = system.get("emulators_by_arch")
    lists = [system.get("emulators"), *(by_arch.values() if isinstance(by_arch, dict) else [])]
    return [e for listed in lists if isinstance(listed, list) for e in listed]


def _runner_links_errors(links, systems: list, runners: dict, cores: dict) -> list[str]:
    """`runner_links` (lume-link 13.2): the link modes of native runners, by runner id."""
    if not isinstance(links, dict):
        return ["runner_links must be an object"]
    errs = []
    for rid, modes in links.items():
        r = runners.get(rid)
        if r is None or r.get("kind") != "native":
            errs.append(f"runner_links {rid}: not a native runner of the image")
            continue
        if rid in cores:
            errs.append(f"runner_links {rid}: a core has the same id")
        users = {s["id"] for s in systems if isinstance(s, dict)
                 and any(isinstance(e, dict) and e.get("runner") == rid for e in _listed(s))}
        errs += link_errors(f"runner {rid}", modes, users, RUNNER_LINK_HOWS)
    return errs


def link_errors(core: str, modes, users: set[str], hows: set[str] = LINK_HOWS) -> list[str]:
    """Errors of the `link` of one core (lume-link D5); `users` are the systems that cite it,
    `hows` the ways it may link (a native runner's: `game`)."""
    if not isinstance(modes, list) or not modes:
        return [f"core {core}: link must be a non-empty list of modes"]
    errs, seen = [], set()
    for m in modes:
        if not isinstance(m, dict):
            errs.append(f"core {core}: a link mode is an object")
            continue
        mid = m.get("id", "?")
        where = f"core {core}: link mode {mid}"
        if not LINK_FIELDS <= set(m) or not set(m) <= LINK_FIELDS | LINK_OPTIONAL:
            errs.append(f"{where}: fields must be {sorted(LINK_FIELDS)} and the optional "
                        f"{sorted(LINK_OPTIONAL)}")
            continue
        if not isinstance(mid, str) or not _LINK_ID.match(mid):
            errs.append(f"{where}: id must be 1 to 64 of [A-Za-z0-9._+-]")
        elif mid in seen:
            errs.append(f"{where}: repeated id")
        seen.add(mid)
        if not isinstance(m["max"], int) or isinstance(m["max"], bool) or not 2 <= m["max"] <= 16:
            errs.append(f"{where}: max must be an integer from 2 to 16")
        if not isinstance(m["how"], str) or m["how"] not in hows:
            errs.append(f"{where}: how must be one of {sorted(hows)}")
        elif m["how"] == "game" and set(m) & {"retroarch", "core_options", "content", "bios",
                                              "game_id", "bios_same", "options_same"}:
            # the game does the network: no RetroArch settings, no core options, every console
            # opens its own copy
            errs.append(f"{where}: a game mode has no retroarch, core_options, content, bios nor "
                        "rules of the machine")
        same = m["same"]
        if (not isinstance(same, list) or not all(isinstance(x, str) for x in same)
                or not set(same) <= LINK_SAME or len(set(same)) != len(same)):
            errs.append(f"{where}: same must be a list of {sorted(LINK_SAME)}")
        elif "core_version" not in same:
            errs.append(f"{where}: same must have core_version (the core version is always the same)")
        elif m["how"] == "input" and "game" not in same:
            # input sync runs the same game on every console and only sends the buttons
            errs.append(f"{where}: an input mode needs the same game")
        systems = m.get("systems", sorted(users))
        if (not isinstance(systems, list) or not systems
                or not all(isinstance(x, str) for x in systems) or not set(systems) <= users):
            errs.append(f"{where}: systems must be a non-empty list of systems of this core")
        paused = m.get("paused", [])
        if (not isinstance(paused, list) or not all(isinstance(x, str) for x in paused)
                or len(set(paused)) != len(paused)
                or (isinstance(systems, list) and not set(paused) <= set(systems))):
            errs.append(f"{where}: paused must be a list of systems of the mode")
        if not _cfg_ok(m.get("retroarch", {})):
            errs.append(f"{where}: retroarch must map [a-z0-9_]+ keys to text without quotes "
                        "or line ends")
        errs += _core_options_errors(where, m)
        errs += _content_errors(where, m)
        errs += _same_errors(where, m, systems)
    return errs


def _same_errors(where: str, m: dict, systems) -> list[str]:
    """`game_id`, `bios_same` and `options_same` of a mode: what else must be equal."""
    errs = []
    if not set(m) & {"game_id", "bios_same", "options_same"}:
        return errs
    if not isinstance(m["same"], list) or "game" not in m["same"]:
        errs.append(f"{where}: game_id, bios_same and options_same need the same game")
    if m.get("game_id", "content") not in LINK_GAME_ID:
        errs.append(f"{where}: game_id must be one of {sorted(LINK_GAME_ID)}")
    bios = m.get("bios_same", {})
    if not isinstance(bios, dict) or not all(
            isinstance(systems, list) and s in systems and isinstance(files, list) and files
            and all(isinstance(f, str) and _BIOS_FILE.match(f) for f in files)
            and len(set(files)) == len(files) for s, files in bios.items()):
        errs.append(f"{where}: bios_same must map systems of the mode to file names of the BIOS folder")
    if not _cfg_ok(m.get("options_same", {})):
        errs.append(f"{where}: options_same must map [a-z0-9_]+ keys to text without quotes "
                    "or line ends")
    return errs


def _content_errors(where: str, m: dict) -> list[str]:
    """`content` and `bios` of a mode (P-150): only the host has the game in a `host` mode."""
    content = m.get("content", "all")
    if content not in LINK_CONTENT:
        return [f"{where}: content must be one of {sorted(LINK_CONTENT)}"]
    if content == "all":
        return [f"{where}: only a content host mode has bios"] if "bios" in m else []
    errs = []
    if m["how"] != "netpacket":
        # the host sends the program over the core's own packets
        errs.append(f"{where}: a content host mode is netpacket")
    if isinstance(m["same"], list) and "game" in m["same"]:
        errs.append(f"{where}: a content host mode cannot ask for the same game")
    bios = m.get("bios", [])
    if (not isinstance(bios, list) or not all(isinstance(b, str) and _BIOS_FILE.match(b) for b in bios)
            or len(set(bios)) != len(bios)):
        errs.append(f"{where}: bios must be a list of file names of the BIOS folder")
    return errs


def content_host(mode: dict) -> bool:
    """Only the console that hosts has the game in this mode (P-150)."""
    return mode.get("content", "all") == "host"


def _cfg_ok(cfg) -> bool:
    return isinstance(cfg, dict) and all(
        isinstance(k, str) and _CFG_KEY.match(k) and isinstance(v, str)
        and not set(v) & {'"', "\n", "\r"} for k, v in cfg.items())


def _core_options_errors(where: str, m: dict) -> list[str]:
    """A `core_options` mode sets the core's options per role; no other mode has them."""
    if m["how"] != "core_options":
        return [f"{where}: only a core_options mode has core_options"] if "core_options" in m else []
    opts = m.get("core_options")
    if not isinstance(opts, dict) or set(opts) != set(LINK_ROLES) or not all(
            isinstance(o, dict) and o and _cfg_ok(o) for o in opts.values()):
        return [f"{where}: core_options must map center and member each to [a-z0-9_]+ keys and "
                "text without quotes or line ends"]
    unknown = sorted({p for o in opts.values() for v in o.values()
                      for p in _LINK_PLACEHOLDER.findall(v)} - LINK_PLACEHOLDERS)
    if unknown:
        return [f"{where}: core_options names unknown {unknown}: {{server_ip}} or "
                "{server_ip_digit_1} to {server_ip_digit_12}"]
    if m["max"] != 2:
        # the core's own link joins two consoles (one server, one client)
        return [f"{where}: a core_options mode links 2 consoles"]
    return []


def link_modes(cat: dict, system_id: str, core: str) -> list[dict]:
    """The link modes of `core` for one system, the preferred first (empty: no link). A paused
    system has none: the consoles do not play it (measuring it again takes a build without
    the pause)."""
    modes = cat["cores"].get(core, {}).get("link", []) or cat.get("runner_links", {}).get(core, [])
    return [m for m in modes if system_id in m.get("systems", [system_id])
            and system_id not in m.get("paused", [])]


def retroarch_lines(mode: dict) -> list[str]:
    """The RetroArch settings of a link mode, as lines of a .cfg."""
    return [f'{k} = "{v}"' for k, v in mode.get("retroarch", {}).items()]


def core_option_values(mode: dict, role: str, server_ip: str) -> dict[str, str]:
    """The core options of `role` (center or member) in a match of a core_options mode, with
    the server's IPv4 address filled in: the center's own address on the link, where it listens,
    or for a member the address it reaches the center at (the PC with `lume link-proxy`)."""
    if role not in LINK_ROLES:
        raise ValueError(f"role must be one of {LINK_ROLES}, not {role!r}")
    addr = ipaddress.IPv4Address(server_ip)
    digits = "".join(f"{int(o):03d}" for o in str(addr).split("."))
    values = {"server_ip": str(addr)} | {f"server_ip_digit_{i}": d
                                         for i, d in enumerate(digits, 1)}
    return {k: _LINK_PLACEHOLDER.sub(lambda p: values[p.group(1)], v)
            for k, v in mode.get("core_options", {}).get(role, {}).items()}


def core_option_lines(mode: dict, role: str, server_ip: str) -> list[str]:
    """core_option_values as lines of a RetroArch core options file (.opt)."""
    return [f'{k} = "{v}"' for k, v in core_option_values(mode, role, server_ip).items()]


def _validate_emulators(sid: str, emulators, runners: dict, cores: dict) -> list[str]:
    if not isinstance(emulators, list):
        return [f"{sid}: emulators must be a list"]
    errs = []
    for e in emulators:
        if not isinstance(e, dict) or "runner" not in e or not set(e) <= {"runner", "core"}:
            errs.append(f"{sid}: an emulator is {{runner, core?}}")
            continue
        runner = runners.get(e["runner"])
        if runner is None:
            errs.append(f"{sid}: runner {e['runner']} is not installed")
            continue
        if runner.get("kind") == "libretro":
            # The two forms must agree: libretro cores are listed only in core/alt_cores
            errs.append(f"{sid}: libretro runner {e['runner']} goes in core/alt_cores, "
                        "not in emulators")
        elif "core" in e:
            errs.append(f"{sid}: runner {e['runner']} is not libretro and takes no core")
    return errs


def core_refs(system: dict) -> set[str]:
    return {system["core"], *system["core_by_arch"].values(), *system["alt_cores"]} - {None}


def default_core(system: dict, arch: str) -> str | None:
    return system["core_by_arch"].get(arch, system["core"])


def emulators(system: dict, arch: str) -> list[dict]:
    """Ordered emulators of a system on `arch`; the first one is the default. An empty list:
    the system is not offered on that architecture.

    The libretro ones come from core/core_by_arch/alt_cores (default core first, then the
    other cores of the system), followed by the `emulators` field and the ones of
    `emulators_by_arch`.
    """
    out = []
    default = default_core(system, arch)
    if default is not None:
        for core in [default, system["core"], *system["alt_cores"]]:
            entry = {"runner": LIBRETRO_RUNNER, "core": core}
            if core is not None and entry not in out:
                out.append(entry)
    listed = [*system["emulators"], *system.get("emulators_by_arch", {}).get(arch, [])]
    return out + [dict(e) for e in listed]


def offered(system: dict, arch: str) -> bool:
    """Whether the consoles of `arch` show the system (lume-core Catalog::retain_offered)."""
    return bool(emulators(system, arch))


def referenced_packages(cat: dict) -> set[str]:
    names = set().union(*(core_refs(s) for s in cat["systems"]))
    names |= {core for s in cat["systems"] for by_arch in s.get("chip_cores", {}).values()
              for core in by_arch.values()}
    return {cat["cores"][n]["package"] for n in names}
