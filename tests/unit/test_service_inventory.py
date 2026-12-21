"""The inventory of the channels between components (docs/SERVICOS.md) against the code
(openspec lume-integration, D5, task 2.1).

Three checks, each naming the path and where it was found:

1. every path under `/run/lume/` or `/run/user/<uid>/lume/` that the code names is in the
   inventory (sections 1 to 16 of docs/SERVICOS.md);
2. every path of the inventory is named by some code (a writer or a reader);
3. no Rust program outside lume-core names a path of the inventory: the programs go through the
   clients of lume-core (`lume_core::paths` names every channel the Rust side uses).

How the code is read (the method at the end of docs/SERVICOS.md, made automatic):

- literal paths in the shell scripts, C, core patches and init scripts of `aports/`, the Rust of
  `lume/`, the Python of `src/lume_tool/`, `scripts/` and `initramfs/`;
- shell paths built from variables (`$USB_RUN/address`, `${CARD_DIR:-$LUME_RUN/card}`): each
  script's assignments, on top of those of `lib.sh` and `logs.sh`, give the folder;
- the Python constants (`EXTRA_CFG = "/run/lume/..."`) and the f-strings built from them;
- the Rust channels of `lume_core::paths` (`Channel::run("...")`, `Channel::runtime("...")`);
- a file the service reads by name from a folder it watches (`case "$name" in trim)`, or
  `"%s/suspend"` in C) counts as named when the same file names the folder and the name.

Out on purpose, as in the method: `tests/` (fake trees repeat the paths), the documentation and
the `#[cfg(test)]` modules of the Rust programs. Temporaries (`.x.tmp`, `x.tmp`) are not channels.
"""

from __future__ import annotations

import re
from dataclasses import dataclass, field
from functools import cache
from pathlib import Path

from lume_tool.paths import REPO_ROOT

DOC = REPO_ROOT / "docs" / "SERVICOS.md"
RUN = "/run/lume"
USER = "/run/user/1000/lume"
ROOTS = (RUN, USER)

# the values the scripts see on the console for the variables nothing assigns
PRODUCTION = {"XDG_RUNTIME_DIR": "/run/user/1000", "LUME_RUN": RUN}

PATH_CHARS = r"[A-Za-z0-9_.<>${}%*-]"
LITERAL = re.compile(
    r"/run/(?:user/(?:\$\(id -u\)|[^/\s\"'`]+)/)?lume(?![A-Za-z0-9_.-])(?:/" + PATH_CHARS + r"+)*"
)
USER_FORM = re.compile(r"^/run/user/[^/]+/lume(?=/|$)")
VARIABLE = re.compile(r"\$\{[^}]*(?:\}|$)|\$\([^)]*\)|\$[A-Za-z_][A-Za-z0-9_]*|\$[0-9#@*?$!]|<[^>]*>|%[a-z]|\{[A-Za-z_][A-Za-z0-9_]*\}")


def norm(path: str) -> str:
    """One spelling for a path: the user folder as uid 1000, every variable part as `*`."""
    path = USER_FORM.sub(USER, path)
    path = VARIABLE.sub("*", path)
    path = re.sub(r"\*+", "*", path)
    path = path.rstrip("}.,;:)'\"/")
    return path


def is_ours(path: str) -> bool:
    return any(path == r or path.startswith(r + "/") for r in ROOTS)


def is_temporary(path: str) -> bool:
    leaf = path.rsplit("/", 1)[-1]
    return any(part.startswith(".") for part in path.split("/")) or leaf.endswith(".tmp") or ".tmp." in leaf


def pattern(path: str) -> re.Pattern[str]:
    return re.compile(re.escape(path).replace(r"\*", "[^/]*"))


def same(a: str, b: str) -> bool:
    return bool(pattern(a).fullmatch(b) or pattern(b).fullmatch(a))


def parent(path: str) -> str:
    return path.rsplit("/", 1)[0]


# ---- the inventory ----


@dataclass(frozen=True)
class Entry:
    path: str
    folder: bool
    line: int


def expand(text: str) -> list[str]:
    m = re.search(r"\{([^{}]*,[^{}]*)\}", text)
    if not m:
        return [text]
    out = []
    for alt in m.group(1).split(","):
        out += expand(text[: m.start()] + alt.strip() + text[m.end() :])
    return out


SPAN = re.compile(r"`([^`]+)`")


@cache
def inventory() -> tuple[Entry, ...]:
    """The paths of sections 1 to 16: the first cell of each table row (with the sibling names
    after `, ` or ` e `), and every path of the list of section 16."""
    text = DOC.read_text(encoding="utf-8")
    entries: list[Entry] = []
    section = ""
    for n, line in enumerate(text.splitlines(), 1):
        if line.startswith("## "):
            section = line[3:].split(".")[0].strip()
            continue
        if not section.isdigit() or int(section) > 16:
            continue
        spans: list[tuple[str, bool]] = []
        if line.startswith("|") and not line.startswith("|---"):
            cell = line.split("|")[1]
            prev_end, first = None, None
            for m in SPAN.finditer(cell):
                s = m.group(1)
                if s.startswith("/run/"):
                    first = s
                    spans.append((s, True))
                elif first is not None and prev_end is not None and cell[prev_end : m.start()].strip() in (",", "e"):
                    spans.append((parent(first.rstrip("/")) + "/" + s, True))
                else:
                    break
                prev_end = m.end()
        elif section == "16":
            spans = [(m.group(1), True) for m in SPAN.finditer(line) if m.group(1).startswith("/run/")]
        for s, _ in spans:
            for p in expand(s):
                if not LITERAL.fullmatch(p.rstrip("/")):
                    continue
                entries.append(Entry(norm(p), p.endswith("/"), n))
    return tuple(e for e in entries if is_ours(e.path))


# ---- the code ----


@dataclass
class Source:
    """One file of the code: the paths it names (with their line) and its text."""

    path: Path
    text: str
    found: list[tuple[str, int]] = field(default_factory=list)

    def name(self) -> str:
        return str(self.path.relative_to(REPO_ROOT))

    def add(self, path: str, line: int) -> None:
        p = norm(path)
        if is_ours(p):
            self.found.append((p, line))


def line_of(text: str, pos: int) -> int:
    return text.count("\n", 0, pos) + 1


def strip_rust_tests(text: str) -> str:
    """The Rust code without its test module (by convention the last item of a file)."""
    m = re.search(r"^#\[cfg\(test\)\]\s*\n\s*mod \w+ \{", text, re.M)
    return text[: m.start()] if m else text


def is_shell(path: Path, text: str) -> bool:
    first = text.split("\n", 1)[0]
    return path.suffix == ".sh" or (first.startswith("#!") and ("sh" in first or "openrc-run" in first))


# Path variables are in capitals by the scripts' convention; a lower-case one (a loop variable, a
# function's local) is never resolved: it stays `*`.
ASSIGN = re.compile(r"^[ \t]*(?:export[ \t]+|local[ \t]+|readonly[ \t]+)?([A-Z_][A-Z0-9_]*)=(\"[^\"\n]*\"|'[^'\n]*'|[^\s;&|]*)", re.M)
EXPANSION = re.compile(r"\$\{([A-Za-z_][A-Za-z0-9_]*)(?::?[-=]([^}]*))?\}|\$([A-Za-z_][A-Za-z0-9_]*)")
SHELL_USE = re.compile(r"(\$\{[A-Z_][A-Z0-9_]*(?::?[-=][^}]*)?\}|\$[A-Z_][A-Z0-9_]*)\"?((?:/" + PATH_CHARS + r"+)+)")


def assignments(text: str) -> dict[str, list[str]]:
    table: dict[str, list[str]] = {}
    for m in ASSIGN.finditer(text):
        value = m.group(2)
        if value[:1] in "\"'":
            value = value[1:-1]
        table.setdefault(m.group(1), []).append(value)
    return table


def self_ref(name: str, value: str) -> bool:
    return re.search(r"\$\{?" + name + r"(?![A-Za-z0-9_])", value) is not None


def resolve(value: str, table: dict[str, list[str]], depth: int = 0) -> list[str]:
    """The values a shell word takes, every variable replaced; an unknown one is `*`. A
    variable takes what the script assigns it (`WATCH_NAME=porthome`); one assigned only as
    `X=${X:-<default>}`, or not at all, takes its default; with neither, the console's value."""
    m = EXPANSION.search(value)
    if not m or depth > 6:
        return [value]
    name = m.group(1) or m.group(3)
    default = m.group(2)
    own = [v for v in table.get(name, []) if not self_ref(name, v)]
    if own:
        options = [o for v in own for o in resolve(v, table, depth + 1)]
    elif name in PRODUCTION and not table.get(name):
        options = [PRODUCTION[name]]
    elif default:
        options = resolve(default, table, depth + 1)
    elif table.get(name):
        options = [o for v in table[name] for o in resolve(v, {**table, name: []}, depth + 1)]
    elif name in PRODUCTION:
        options = [PRODUCTION[name]]
    else:
        options = ["*"]
    out: list[str] = []
    for o in dict.fromkeys(options):
        out += resolve(value[: m.start()] + o + value[m.end() :], table, depth + 1)
    return list(dict.fromkeys(out))[:16]


LIB = REPO_ROOT / "aports" / "lume-core" / "files" / "usr" / "libexec" / "lume"


@cache
def shell_globals() -> dict[str, list[str]]:
    table: dict[str, list[str]] = {}
    for f in ("lib.sh", "logs.sh"):
        for k, v in assignments((LIB / f).read_text(encoding="utf-8")).items():
            table.setdefault(k, []).extend(v)
    return table


def scan_shell(src: Source) -> None:
    # the script's own assignments win over those of lib.sh (port-home moves LUME_RUN); an
    # inotifyd handler `<name>-event` runs in the environment of its watcher `<name>`
    table = dict(shell_globals())
    watcher = src.path.with_name(src.path.name.removesuffix("-event"))
    if src.path.name.endswith("-event") and watcher.is_file():
        table.update(assignments(watcher.read_text(encoding="utf-8")))
    table.update(assignments(src.text))
    for m in ASSIGN.finditer(src.text):
        for p in resolve(m.group(2).strip("\"'"), table):
            if not any(c.isspace() for c in p):
                src.add(p, line_of(src.text, m.start()))
    for m in SHELL_USE.finditer(src.text):
        for p in resolve(m.group(1) + m.group(2), table):
            src.add(p, line_of(src.text, m.start()))
        # a request folder read by name (`$CARD_DIR/$name`, then `case "$name" in trim) ...`):
        # each name of the case is a path of the folder
        last = re.fullmatch(r"\$\{?([a-z_][a-z0-9_]*)\}?", m.group(2).rsplit("/", 1)[-1])
        if last:
            for case in re.finditer(r"case \"\$" + last.group(1) + r"\" in(.*?)\besac\b", src.text, re.S):
                for label in re.findall(r"^\s*([A-Za-z0-9._|-]+)\)", case.group(1), re.M):
                    for name in label.split("|"):
                        if not name.startswith("."):
                            for base in resolve(m.group(1) + m.group(2).rsplit("/", 1)[0], table):
                                src.add(base + "/" + name, line_of(src.text, case.start()))
    # the functions of lib.sh the script calls run with its variables (watch_tree's FIFO is
    # `$LUME_RUN/watch.$WATCH_NAME` of the script that calls it)
    if "lib.sh" in src.text and src.path.name not in ("lib.sh", "logs.sh"):
        for name, body in lib_functions().items():
            call = re.search(r"(?<![\w-])" + name + r"(?![\w-])", src.text)
            if call:
                for m in SHELL_USE.finditer(body):
                    for p in resolve(m.group(1) + m.group(2), table):
                        src.add(p, line_of(src.text, call.start()))


@cache
def lib_functions() -> dict[str, str]:
    """The functions of lib.sh: name and body."""
    text = (LIB / "lib.sh").read_text(encoding="utf-8")
    return {m.group(1): m.group(2) for m in re.finditer(r"^([a-z_][a-z0-9_]*)\(\) \{\n(.*?)^\}", text, re.M | re.S)}


PY_CONST = re.compile(r"^([A-Z_][A-Z0-9_]*)\s*=\s*[\"'](/run/[^\"']*)[\"']", re.M)


def scan_python(src: Source) -> None:
    consts = dict(PY_CONST.findall(src.text))
    for name, value in consts.items():
        for m in re.finditer(r"\{" + name + r"\}((?:/" + PATH_CHARS + r"+)+)|\b" + name + r"\s*\+\s*[\"']((?:/" + PATH_CHARS + r"+)+)", src.text):
            src.add(value + (m.group(1) or m.group(2)), line_of(src.text, m.start()))


CHANNEL = re.compile(r"pub const ([A-Z][A-Z0-9_]*): Channel = Channel::(run|runtime)\(\"([^\"]+)\"\)")
PATHS_RS = REPO_ROOT / "lume" / "lume-core" / "src" / "paths.rs"


@cache
def rust_channels() -> dict[str, str]:
    """`lume_core::paths`: the constant's name and the channel's path."""
    return {name: (RUN if base == "run" else USER) + "/" + rel for name, base, rel in CHANNEL.findall(PATHS_RS.read_text(encoding="utf-8"))}


def scan_rust(src: Source) -> None:
    for m in CHANNEL.finditer(src.text):
        src.add((RUN if m.group(2) == "run" else USER) + "/" + m.group(3), line_of(src.text, m.start()))
    for m in re.finditer(r"paths::([A-Z][A-Z0-9_]*)\b", src.text):
        if m.group(1) in rust_channels():
            src.add(rust_channels()[m.group(1)], line_of(src.text, m.start()))
    for m in re.finditer(r"service_dir\(\"([^\"]+)\"\)", src.text):
        src.add(RUN + "/" + m.group(1), line_of(src.text, m.start()))


def code_files() -> list[Path]:
    files: list[Path] = []
    # the build's own folders of an aport (git-ignored copies: stage/, and abuild's src/, pkg/,
    # tmp/) hold the sources of an older build, not the code
    build_dirs = {"stage", "src", "pkg", "tmp"}
    for p in sorted((REPO_ROOT / "aports").rglob("*")):
        rel = p.relative_to(REPO_ROOT).parts
        if len(rel) > 3 and rel[2] in build_dirs:
            continue
        if p.is_file() and "tests" not in rel and p.suffix != ".md":
            files.append(p)
    for top in ("lume",):
        for p in sorted((REPO_ROOT / top).rglob("*.rs")):
            rel = p.relative_to(REPO_ROOT).parts
            if "target" not in rel and "tests" not in rel:
                files.append(p)
    for top in ("src/lume_tool", "scripts", "initramfs"):
        d = REPO_ROOT / top
        if d.is_dir():
            files += [p for p in sorted(d.rglob("*")) if p.is_file() and p.suffix != ".md" and "__pycache__" not in p.parts]
    return files


@cache
def sources() -> tuple[Source, ...]:
    out = []
    for p in code_files():
        try:
            text = p.read_text(encoding="utf-8")
        except (UnicodeDecodeError, OSError):
            continue
        if p.suffix == ".rs":
            text = strip_rust_tests(text)
        src = Source(p, text)
        for m in LITERAL.finditer(text):
            src.add(m.group(0), line_of(text, m.start()))
        if p.suffix == ".rs":
            scan_rust(src)
        elif p.suffix == ".py":
            scan_python(src)
        elif is_shell(p, text):
            scan_shell(src)
        if src.found:
            out.append(src)
    return tuple(out)


# ---- the checks ----


def documented(path: str, entries: tuple[Entry, ...]) -> bool:
    if path in ROOTS or any(same(path, e.path) for e in entries):
        return True
    # a folder of documented channels
    if any(e.path.startswith(path + "/") for e in entries):
        return True
    # inside a documented folder whose content the inventory does not list one by one
    for f in (e for e in entries if e.folder):
        if path.startswith(f.path + "/") and not any(o.path.startswith(f.path + "/") for o in entries):
            return True
    # a fully variable name in a documented folder (`$CARD_DIR/$name`)
    return path.endswith("/*") and documented(parent(path), entries)


def token(leaf: str) -> re.Pattern[str]:
    body = re.escape(leaf).replace(r"\*", r"[A-Za-z0-9_.${}-]*")
    return re.compile(r"(?<![A-Za-z0-9_.-])" + body + r"(?![A-Za-z0-9_-])")


def used(entry: Entry, srcs: tuple[Source, ...]) -> bool:
    for src in srcs:
        for p, _ in src.found:
            if not p.endswith("/*") and same(p, entry.path):
                return True
            if entry.folder and p.startswith(entry.path + "/"):
                return True
    # read or written by name in a service's folder the same file names (not in the two roots,
    # which nearly every file names: there the whole path must be found)
    folder, leaf = parent(entry.path), entry.path.rsplit("/", 1)[-1]
    if folder in ROOTS:
        return False
    t = token(leaf)
    for src in srcs:
        if any(p == folder or p.startswith(folder + "/") for p, _ in src.found) and t.search(src.text):
            return True
    return False


def test_the_inventory_is_read():
    entries = inventory()
    paths = {e.path for e in entries}
    # a few of every kind: a table row, siblings, braces, section 16, the user folder
    for p in (
        "/run/lume/power",
        "/run/lume/usb/udhcpd.leases",
        "/run/lume/logs/metrics.header",
        "/run/user/1000/lume/state-slot",
        "/run/user/1000/lume/porthome.big-card",
        "/run/lume/usb/link.*.pid",
        "/run/lume/sleep.usb.pid",
        "/run/lume/logs/kmsg.fifo",
        "/run/user/1000/lume/link-want",
    ):
        assert p in paths, p
    assert len(entries) > 100
    assert rust_channels()["AUDIO_OUTPUT"] == "/run/lume/audio/output"


def test_every_path_in_the_code_is_in_the_inventory():
    entries = inventory()
    missing = sorted(
        {(p, f"{s.name()}:{n}") for s in sources() for p, n in s.found if not is_temporary(p) and not documented(p, entries)}
    )
    assert not missing, "paths in the code missing from docs/SERVICOS.md:\n" + "\n".join(f"  {p}  ({w})" for p, w in missing)


def test_every_path_in_the_inventory_is_used():
    srcs = sources()
    unused = [e for e in inventory() if not used(e, srcs)]
    assert not unused, "paths of docs/SERVICOS.md no code names:\n" + "\n".join(f"  {e.path}  (line {e.line})" for e in unused)


# ---- the Rust programs use the clients ----

PROGRAMS = ("lume-ui", "lume-run", "lume-menu", "lume-link", "lume-index")


def inventory_names() -> set[str]:
    """What a program would write to name a channel itself: its path under the root folder, its
    folders and its last name (`audio/output`, `audio`, `output`), when not variable."""
    names = set()
    for e in inventory():
        root = RUN if e.path.startswith(RUN + "/") else USER
        rel = e.path[len(root) + 1 :]
        parts = rel.split("/")
        for n in [rel, parts[-1]] + ["/".join(parts[:i]) for i in range(1, len(parts))]:
            if n and "*" not in n:
                names.add(n)
    return names


STR_CONST = re.compile(r"const ([A-Z][A-Z0-9_]*): &str = \"([^\"]*)\";")


def program_files() -> list[Path]:
    out = []
    for prog in PROGRAMS:
        for p in sorted((REPO_ROOT / "lume" / prog / "src").rglob("*.rs")):
            if p.name != "testutil.rs":
                out.append(p)
    return out


# A folder of the channels as the programs hold it: `runtime`, `self.runtime`, `run`, `card_run`,
# `paths::run()`, `sleep_dir`...
RUN_FOLDER = re.compile(r"(?:^|[.:_])(?:runtime|run|run_dir|sleep_dir|logs_dir)(?:\(\))?$|paths::\w+\(\)$")
JOIN = re.compile(r"([A-Za-z_][\w.:]*(?:\(\))?)\.join\(\s*(\"[^\"]+\"|&?(?:[a-z_][a-z0-9_]*::)*[A-Z][A-Z0-9_]*)\s*\)")


def hand_built(text: str, names: set[str], consts: dict[str, str]) -> list[tuple[int, str]]:
    """Where `text` names a channel itself: a `/run/` literal, `service_dir`, or a channel's name
    joined to a folder of the channels (a literal, or a constant whose value is one)."""
    found = []
    for m in re.finditer(r"\"(/run/[^\"]*)\"", text):
        found.append((line_of(text, m.start()), m.group(1)))
    for m in re.finditer(r"service_dir\(", text):
        found.append((line_of(text, m.start()), "service_dir(...)"))
    for m in JOIN.finditer(text):
        arg = m.group(2)
        value = arg[1:-1] if arg.startswith('"') else consts.get(arg.lstrip("&").rsplit("::", 1)[-1])
        if value in names and ("/" in value or RUN_FOLDER.search(m.group(1))):
            found.append((line_of(text, m.start()), f"{m.group(1)}.join({arg})"))
    return found


def rust_str_consts() -> dict[str, str]:
    consts: dict[str, str] = {}
    for p in sorted((REPO_ROOT / "lume").rglob("*.rs")):
        if "target" not in p.parts:
            consts.update(STR_CONST.findall(p.read_text(encoding="utf-8")))
    return consts


def test_the_rust_programs_name_no_channel_by_hand():
    names, consts = inventory_names(), rust_str_consts()
    bad = []
    for p in program_files():
        text = strip_rust_tests(p.read_text(encoding="utf-8"))
        for n, what in hand_built(text, names, consts):
            bad.append(f"  {p.relative_to(REPO_ROOT)}:{n}: {what}")
    assert not bad, "Rust programs naming a channel outside the lume-core clients:\n" + "\n".join(bad)


def test_every_rust_channel_is_in_the_list():
    text = PATHS_RS.read_text(encoding="utf-8")
    listed = re.search(r"pub const CHANNELS: &\[Channel\] = &\[(.*?)\];", text, re.S)
    assert listed, "lume_core::paths::CHANNELS"
    assert sorted(re.findall(r"[A-Z][A-Z0-9_]*", listed.group(1))) == sorted(rust_channels())


def test_the_hand_built_check_catches_each_form():
    names = {"hud", "audio/output", "output"}
    consts = {"HUD_FILE": "hud", "OTHER": "theme.toml"}
    text = (
        'let a = PathBuf::from("/run/lume/audio/output");\n'
        "let b = lume_core::paths::service_dir(\"usb\");\n"
        'let c = self.runtime.join("hud");\n'
        "let d = runtime.join(&crate::x::HUD_FILE);\n"
        'let e = lume_core::paths::run().join("audio/output");\n'
        'let f = dir.join("audio/output");\n'
        'let g = theme.join("icons");\n'
        "let h = runtime.join(OTHER);\n"
        'let i = battery.join("output");\n'
    )
    assert [n for n, _ in hand_built(text, names, consts)] == [1, 2, 3, 4, 5, 6]


def test_the_shell_variables_resolve():
    table = {"LUME_RUN": ["${LUME_RUN:-/run/lume}"], "USB_RUN": ["${USB_RUN:-/run/lume/usb}"], "CARD_DIR": ["${CARD_DIR:-$LUME_RUN/card}"]}
    assert resolve("$USB_RUN/address", table) == ["/run/lume/usb/address"]
    assert resolve("${CARD_DIR}/status", table) == ["/run/lume/card/status"]
    assert resolve("${XDG_RUNTIME_DIR:-/tmp}/mesa", table) == ["/run/user/1000/mesa"]
    assert norm("/run/user/<uid>/lume/link-want") == USER + "/link-want"
    assert norm("/run/lume/usb/link.$4.pid") == "/run/lume/usb/link.*.pid"
    assert norm("/run/lume/power.") == "/run/lume/power"
    assert norm("/run/lume/watch.${WATCH_NAME") == "/run/lume/watch.*"
