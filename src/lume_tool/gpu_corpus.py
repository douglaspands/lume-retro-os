"""Shader corpus of lume-gpu (task 4.2, design D4): capture switch and `lume gpu corpus import`.

Capture (on the device, only during a bench segment):
- GLES: Mesa's `MESA_SHADER_CAPTURE_PATH` (src/mesa/main/shaderapi.c, Mesa 26.1.6): at each
  program link Mesa writes `<path>/<program id>[-<n>].shader_test`, a `[require]` section
  (`GLSL ES >= x.yy`, optional `SSO ENABLED`) followed by one `[<stage> shader]` section with
  the source of each attached shader.
- Vulkan: the Fossilize layer (`VK_LAYER_fossilize`), loaded as an implicit layer by
  `FOSSILIZE=1`, writes `<FOSSILIZE_DUMP_PATH>.<hash>.<n>.foz`. It is not packaged yet: lume-run
  sets its variables only when the layer manifest is installed.
- The switch: the bench runner (1.5) runs `capture_on_script()` over SSH before the segment
  and `capture_off_script()` after it. lume-run reads `/run/lume/gpu-capture` (one line, the
  capture folder) at every game start and adds the variables to that game only
  (lume/lume-run/src/gameenv.rs); without the switch, a game never gets them, and the
  inherited environment or a runner cannot set them either.

Import (on the PC): every captured file is normalized (see `normalize_shader_test` and
`strip_spirv`), named by the sha256 of the normalized content, stored under
`var/lume-gpu/corpus/<api>/` of the main repository (out of git), and recorded in the
manifest `docs/gpu/corpus-manifest.toml` (in git): hash, API, stages and the uses (origin,
class, core id). No game name and no path ever reaches the manifest (`check_no_names`).
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shlex
import struct
import sys
import tomllib
from dataclasses import dataclass, field
from pathlib import Path

from lume_tool.bench_formats import CLASSES, FormatError, check_no_names

SCHEMA_VERSION = 1
ORIGINS = ("core", "ppsspp", "port", "ui")
APIS = ("gles", "vulkan")
STAGES = ("vertex", "tess-ctrl", "tess-eval", "geometry", "fragment", "compute")

CAPTURE_SWITCH = "/run/lume/gpu-capture"
CAPTURE_DIR = "/run/lume/gpu-capture.d"
GAME_USER = "game"

_HASH_RE = re.compile(r"^[0-9a-f]{64}$")
_CORE_RE = re.compile(r"^[a-z0-9][a-z0-9._-]{0,63}$")
_SAFE_DIR_RE = re.compile(r"^/[A-Za-z0-9/_.-]*$")


class CorpusError(ValueError):
    """A capture that cannot enter the corpus, or a manifest that does not follow its format."""


# ---------------------------------------------------------------------------------------------
# Capture switch (device side, sent by the bench runner)


def _check_capture_dir(capture_dir: str) -> str:
    if not _SAFE_DIR_RE.match(capture_dir) or ".." in capture_dir.split("/") or capture_dir == "/":
        raise CorpusError(f"capture folder must be an absolute plain path: {capture_dir!r}")
    return capture_dir.rstrip("/")


def capture_on_script(capture_dir: str = CAPTURE_DIR, user: str = GAME_USER,
                      switch: str = CAPTURE_SWITCH) -> str:
    """Shell script (run as root on the device) that turns the capture on for the next games.

    A fresh capture folder with `gles/` and `vulkan/`, owned by the game user, then the switch
    written atomically. lume-run reads it at each game start.
    """
    d = shlex.quote(_check_capture_dir(capture_dir))
    s = shlex.quote(switch)
    return "\n".join([
        "set -e",
        f"rm -rf {d}",
        f"mkdir -p {d}/gles {d}/vulkan",
        f"chown -R {shlex.quote(user)} {d}",
        f"printf '%s\\n' {d} > {s}.tmp",
        f"mv -f {s}.tmp {s}",
        "",
    ])


def capture_off_script(switch: str = CAPTURE_SWITCH) -> str:
    """Shell script that turns the capture off (the captured files stay for the collection)."""
    return f"rm -f {shlex.quote(switch)}\n"


# ---------------------------------------------------------------------------------------------
# GLES: .shader_test normalization

_SECTION_RE = re.compile(r"^\[(.+)\]\s*$")
_STAGE_SECTIONS = {
    "vertex shader": "vertex",
    "tessellation control shader": "tess-ctrl",
    "tessellation evaluation shader": "tess-eval",
    "geometry shader": "geometry",
    "fragment shader": "fragment",
    "compute shader": "compute",
}
_LINE_DIRECTIVE_RE = re.compile(r"^#\s*line\b")
_INCLUDE_RE = re.compile(r"^#\s*include\b")
_WS_RE = re.compile(r"[ \t\f\v]+")


def strip_glsl_comments(src: str) -> str:
    """Remove `//` and `/* */` comments (GLSL has no string literals); newlines are kept."""
    out: list[str] = []
    i, n = 0, len(src)
    while i < n:
        c = src[i]
        if c == "/" and i + 1 < n and src[i + 1] == "/":
            j = src.find("\n", i)
            i = n if j < 0 else j
        elif c == "/" and i + 1 < n and src[i + 1] == "*":
            j = src.find("*/", i + 2)
            body = src[i + 2:] if j < 0 else src[i + 2:j]
            out.append(" " + "\n" * body.count("\n"))
            i = n if j < 0 else j + 2
        else:
            out.append(c)
            i += 1
    return "".join(out)


def _clean_lines(text: str, where: str) -> list[str]:
    lines = []
    for raw in text.splitlines():
        line = _WS_RE.sub(" ", raw).strip()
        if not line or _LINE_DIRECTIVE_RE.match(line):
            continue
        if '"' in line or _INCLUDE_RE.match(line):
            raise CorpusError(f"{where}: a quoted string or #include is left after normalization")
        if not line.isascii():
            raise CorpusError(f"{where}: non-ASCII text is left after normalization")
        lines.append(line)
    return lines


def normalize_shader_test(text: str) -> tuple[str, list[str]]:
    """Normalized `.shader_test` and its stages.

    Rules: comments removed (they may name a game, an author or a file), `#line` directives
    removed, whitespace collapsed, blank lines dropped, line endings `\\n`. Only `[require]`
    and the shader sections are kept, in their order. A quoted string (`#include`, `#line`
    with a file, `#pragma` with text) or non-ASCII text left after that refuses the file.
    """
    sections: list[tuple[str, list[str]]] = []
    current: list[str] | None = None
    for raw in text.replace("\r\n", "\n").replace("\r", "\n").split("\n"):
        m = _SECTION_RE.match(raw.strip()) if raw.startswith("[") else None
        if m:
            current = []
            sections.append((m.group(1).strip().lower(), current))
        elif current is not None:
            current.append(raw)
        elif raw.strip():
            raise CorpusError("shader_test: text before the first section")
    out: list[str] = []
    stages: list[str] = []
    for name, body in sections:
        if name == "require":
            # '#' starts a comment line of the shader_test format itself
            body = [ln for ln in body if not ln.lstrip().startswith("#")]
            lines = _clean_lines("\n".join(body), "[require]")
        elif name in _STAGE_SECTIONS:
            lines = _clean_lines(strip_glsl_comments("\n".join(body)), f"[{name}]")
            if not lines:
                raise CorpusError(f"shader_test: empty [{name}]")
            stage = _STAGE_SECTIONS[name]
            if stage not in stages:
                stages.append(stage)
        else:
            raise CorpusError(f"shader_test: unexpected section [{name}]")
        out.append(f"[{name}]")
        out.extend(lines)
        out.append("")
    if not stages:
        raise CorpusError("shader_test: no shader section")
    return "\n".join(out), sorted(stages, key=STAGES.index)


# ---------------------------------------------------------------------------------------------
# Vulkan: SPIR-V debug stripping

_SPV_MAGIC = 0x07230203
# OpSourceContinued, OpSource, OpSourceExtension, OpName, OpMemberName, OpString, OpLine,
# OpNoLine, OpModuleProcessed, OpDecorateString, OpMemberDecorateString: names, file names,
# source text and string decorations, none of which changes the generated code
_SPV_DEBUG_OPS = frozenset({2, 3, 4, 5, 6, 7, 8, 317, 330, 5632, 5633})
_SPV_EXT_INST_IMPORT = 11
_SPV_ENTRY_POINT = 15
_SPV_EXEC_MODELS = {0: "vertex", 1: "tess-ctrl", 2: "tess-eval", 3: "geometry", 4: "fragment",
                    5: "compute"}
_IDENT_RE = re.compile(r"^[A-Za-z_][A-Za-z0-9_]{0,63}$")


def _spv_string(words: list[int]) -> str:
    raw = b"".join(struct.pack("<I", w) for w in words)
    return raw.split(b"\0", 1)[0].decode("utf-8", "replace")


def strip_spirv(data: bytes) -> tuple[bytes, list[str]]:
    """SPIR-V module without debug information (little-endian) and its stages.

    Debug instructions are dropped (see `_SPV_DEBUG_OPS`). A module that imports a
    `NonSemantic.*` instruction set (debug info as instructions) or whose entry point name is
    not a plain identifier is refused rather than guessed.
    """
    if len(data) < 20 or len(data) % 4:
        raise CorpusError("spirv: not a SPIR-V module (size)")
    magic = struct.unpack_from("<I", data)[0]
    if magic == _SPV_MAGIC:
        fmt = "<%dI"
    elif magic == int.from_bytes(struct.pack("<I", _SPV_MAGIC), "big"):
        fmt = ">%dI"
    else:
        raise CorpusError("spirv: not a SPIR-V module (magic)")
    words = list(struct.unpack(fmt % (len(data) // 4), data))
    out = words[:5]
    stages: list[str] = []
    i = 5
    while i < len(words):
        count, op = words[i] >> 16, words[i] & 0xFFFF
        if count == 0 or i + count > len(words):
            raise CorpusError("spirv: truncated instruction")
        inst = words[i:i + count]
        i += count
        if op in _SPV_DEBUG_OPS:
            continue
        if op == _SPV_EXT_INST_IMPORT and _spv_string(inst[2:]).startswith("NonSemantic."):
            raise CorpusError("spirv: NonSemantic debug instructions are not supported")
        if op == _SPV_ENTRY_POINT:
            model = _SPV_EXEC_MODELS.get(inst[1])
            if model is None:
                raise CorpusError(f"spirv: unsupported execution model {inst[1]}")
            if not _IDENT_RE.match(_spv_string(inst[3:])):
                raise CorpusError("spirv: entry point name is not a plain identifier")
            if model not in stages:
                stages.append(model)
        out.extend(inst)
    if not stages:
        raise CorpusError("spirv: no entry point")
    return struct.pack("<%dI" % len(out), *out), sorted(stages, key=STAGES.index)


# ---------------------------------------------------------------------------------------------
# Manifest


@dataclass
class Shader:
    hash: str
    api: str
    stages: list[str]
    uses: list[dict] = field(default_factory=list)  # {"origin", "class", "core"?}


def _use(origin: str, cls: str, core: str | None) -> dict:
    if origin not in ORIGINS:
        raise CorpusError(f"origin '{origin}' not in {list(ORIGINS)}")
    if cls not in CLASSES:
        raise CorpusError(f"class '{cls}' not in {list(CLASSES)}")
    use = {"origin": origin, "class": cls}
    if core is not None:
        if origin != "core":
            raise CorpusError("a core id goes only with origin 'core'")
        if not _CORE_RE.match(core):
            raise CorpusError(f"core id must be a lowercase slug: {core!r}")
        use["core"] = core
    return use


def parse_manifest(data: dict) -> dict[str, Shader]:
    try:
        check_no_names(data, "corpus-manifest")
    except FormatError as e:
        raise CorpusError(str(e)) from e
    if set(data) - {"schema_version", "shader"} or data.get("schema_version") != SCHEMA_VERSION:
        raise CorpusError(f"corpus-manifest: schema_version must be {SCHEMA_VERSION}, "
                          "fields schema_version and shader only")
    out: dict[str, Shader] = {}
    for i, e in enumerate(data.get("shader", [])):
        w = f"corpus-manifest.shader[{i}]"
        if not isinstance(e, dict) or set(e) != {"hash", "api", "stages", "uses"}:
            raise CorpusError(f"{w}: fields hash, api, stages, uses required, no others")
        if not isinstance(e["hash"], str) or not _HASH_RE.match(e["hash"]):
            raise CorpusError(f"{w}.hash: 64 lowercase hex characters")
        if e["hash"] in out:
            raise CorpusError(f"{w}.hash: duplicate")
        if e["api"] not in APIS:
            raise CorpusError(f"{w}.api: not in {list(APIS)}")
        if not e["stages"] or any(s not in STAGES for s in e["stages"]):
            raise CorpusError(f"{w}.stages: non-empty, each in {list(STAGES)}")
        if not isinstance(e["uses"], list) or not e["uses"]:
            raise CorpusError(f"{w}.uses: non-empty list")
        uses = []
        for u in e["uses"]:
            if not isinstance(u, dict) or set(u) - {"origin", "class", "core"}:
                raise CorpusError(f"{w}.uses: fields origin, class, core only")
            uses.append(_use(u.get("origin", ""), u.get("class", ""), u.get("core")))
        out[e["hash"]] = Shader(e["hash"], e["api"], list(e["stages"]), uses)
    return out


def manifest_to_toml(shaders: dict[str, Shader]) -> str:
    lines = [
        "# Shader corpus manifest of lume-gpu (D4), written by `lume gpu corpus import`.",
        "# The shaders themselves live in var/lume-gpu/corpus/ (out of git). No game names, no paths.",
        f"schema_version = {SCHEMA_VERSION}",
        "",
    ]
    for h in sorted(shaders):
        s = shaders[h]
        uses = ", ".join(
            "{ " + ", ".join(f"{k} = {json.dumps(u[k])}" for k in ("origin", "class", "core") if k in u) + " }"
            for u in sorted(s.uses, key=lambda u: (u["origin"], u["class"], u.get("core", "")))
        )
        lines += [
            "[[shader]]",
            f"hash = {json.dumps(s.hash)}",
            f"api = {json.dumps(s.api)}",
            f"stages = {json.dumps(s.stages)}",
            f"uses = [{uses}]",
            "",
        ]
    return "\n".join(lines)


def load_manifest(path: Path) -> dict[str, Shader]:
    path = Path(path)
    if not path.exists():
        return {}
    try:
        data = tomllib.loads(path.read_text(encoding="utf-8"))
    except tomllib.TOMLDecodeError as e:
        raise CorpusError(f"{path}: invalid TOML: {e}") from e
    return parse_manifest(data)


def save_manifest(path: Path, shaders: dict[str, Shader]) -> None:
    text = manifest_to_toml(shaders)
    parse_manifest(tomllib.loads(text))  # never write what the loader would refuse
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(path.suffix + ".tmp")
    tmp.write_text(text, encoding="utf-8")
    os.replace(tmp, path)


# ---------------------------------------------------------------------------------------------
# Import


@dataclass
class ImportResult:
    added: list[str] = field(default_factory=list)  # new hashes stored
    duplicates: list[str] = field(default_factory=list)  # hashes already in the corpus
    skipped: list[tuple[str, str]] = field(default_factory=list)  # (file, reason): left alone
    refused: list[tuple[str, str]] = field(default_factory=list)  # (file, reason): privacy/format


_EXT = {"gles": ".shader_test", "vulkan": ".spv"}


def _normalize(p: Path) -> tuple[str, bytes, list[str]]:
    if p.suffix == ".shader_test":
        text, stages = normalize_shader_test(p.read_bytes().decode("utf-8", "replace"))
        return "gles", text.encode("ascii"), stages
    data, stages = strip_spirv(p.read_bytes())
    return "vulkan", data, stages


def import_dir(src: Path, *, origin: str, cls: str, core: str | None, store: Path,
               manifest: Path) -> ImportResult:
    """Import every capture under `src` into `store` and record it in `manifest`."""
    use = _use(origin, cls, core)
    src = Path(src)
    if not src.is_dir():
        raise CorpusError(f"{src}: not a folder")
    shaders = load_manifest(manifest)
    res = ImportResult()
    for p in sorted(x for x in src.rglob("*") if x.is_file()):
        rel = str(p.relative_to(src))
        if p.suffix == ".foz":
            res.skipped.append((rel, "Fossilize database: needs the Fossilize tools to "
                                     "sanitize it (not packaged yet)"))
            continue
        if p.suffix not in (".shader_test", ".spv"):
            res.skipped.append((rel, "not a capture (.shader_test or .spv)"))
            continue
        try:
            api, data, stages = _normalize(p)
        except CorpusError as e:
            res.refused.append((rel, str(e)))
            continue
        h = hashlib.sha256(data).hexdigest()
        dest = Path(store) / api / (h + _EXT[api])
        if not dest.exists():
            dest.parent.mkdir(parents=True, exist_ok=True)
            tmp = dest.with_suffix(".tmp")
            tmp.write_bytes(data)
            os.replace(tmp, dest)
        s = shaders.get(h)
        if s is None:
            shaders[h] = Shader(h, api, stages, [use])
            res.added.append(h)
        else:
            if use not in s.uses:
                s.uses.append(use)
            res.duplicates.append(h)
    save_manifest(manifest, shaders)
    return res


def default_store() -> Path:
    """`var/lume-gpu/corpus/` of the main repository (a worktree shares it)."""
    from lume_tool.paths import REPO_ROOT, _main_repo_root

    return _main_repo_root(REPO_ROOT) / "var" / "lume-gpu" / "corpus"


def default_manifest() -> Path:
    from lume_tool.paths import REPO_ROOT

    return REPO_ROOT / "docs" / "gpu" / "corpus-manifest.toml"


def add_parser(sub: argparse._SubParsersAction) -> None:
    """`lume gpu corpus import` (other `lume gpu` actions join the same parser)."""
    g = sub.add_parser("gpu", help="GPU driver work of lume-gpu: shader corpus, shader-db, "
                                   "conformance")
    gs = g.add_subparsers(dest="gpu_command", required=True, metavar="<action>")
    c = gs.add_parser("corpus", help="the shader corpus (var/lume-gpu/corpus/, manifest in docs/gpu/)")
    cs = c.add_subparsers(dest="corpus_command", required=True, metavar="<action>")
    i = cs.add_parser("import", help="import captured shaders (.shader_test, .spv): named by "
                                     "hash, stored out of git, recorded in the manifest")
    i.add_argument("dir", type=Path, help="folder with the captured files")
    i.add_argument("--origin", required=True, choices=ORIGINS)
    i.add_argument("--class", dest="cls", required=True, choices=CLASSES)
    i.add_argument("--core", help="libretro core id (origin core only)")
    i.add_argument("--store", type=Path, help="corpus folder (default: var/lume-gpu/corpus/)")
    i.add_argument("--manifest", type=Path,
                   help="manifest (default: docs/gpu/corpus-manifest.toml)")
    from lume_tool import gpu_conformance  # lume-gpu 4.5: `lume gpu conformance`

    gpu_conformance.add_parser(gs)

    from lume_tool import gpu_shaderdb  # lume-gpu 4.1: `lume gpu shaderdb`, `shaderdb-diff`

    gpu_shaderdb.add_parser(gs)


def main_gpu(args: argparse.Namespace) -> int:
    if args.gpu_command == "shaderdb":
        from lume_tool.gpu_shaderdb import main_shaderdb

        return main_shaderdb(args)
    if args.gpu_command == "shaderdb-diff":
        from lume_tool.gpu_shaderdb import main_shaderdb_diff

        return main_shaderdb_diff(args)
    if args.gpu_command == "conformance":
        from lume_tool.gpu_conformance import main_conformance

        return main_conformance(args)
    if args.gpu_command != "corpus" or args.corpus_command != "import":
        return 2
    try:
        res = import_dir(args.dir, origin=args.origin, cls=args.cls, core=args.core,
                         store=args.store or default_store(),
                         manifest=args.manifest or default_manifest())
    except CorpusError as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    for rel, why in res.skipped:
        print(f"skipped: {rel}: {why}", file=sys.stderr)
    for rel, why in res.refused:
        print(f"refused: {rel}: {why}", file=sys.stderr)
    print(f"corpus: {len(res.added)} new, {len(res.duplicates)} already there, "
          f"{len(res.skipped)} skipped, {len(res.refused)} refused")
    return 1 if res.refused else 0
