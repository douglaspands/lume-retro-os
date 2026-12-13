"""Fossilize databases (.foz) for the shader corpus of lume-gpu (task 4.11, design D4).

The Fossilize layer (aports/fossilize) writes what a Vulkan game creates (shader modules,
layouts, render passes, pipelines) into a stream archive, read here from Fossilize's own
description (fossilize_db.cpp, StreamArchive, at the commit of aports/fossilize):

- a 16-byte header: `\\x81FOSSILIZEDB`, three zero bytes, the format version (6; 5 is still
  read by Fossilize);
- entries: 40 ASCII hex characters (the resource tag as 24 digits, then the 64-bit key as 16),
  four little-endian uint32 (stored size, flags 1 = raw or 2 = deflate/zlib, CRC32 of the
  stored bytes or 0, size after decompression) and the stored bytes. A truncated last entry is
  ignored, as Fossilize does.

Each payload is a JSON document (`{"version": 6, "<kind>": {"<key>": {...}}}`); a shader module
adds, after a `\\0`, its SPIR-V words as varints (varint.cpp).

What can identify a game, and what the sanitizer does with it:
- tag 0, application info: `applicationName`, `engineName` and their versions. Rewritten with
  only `apiVersion` (and the `physicalDeviceFeatures`, which change how the driver compiles);
  its key (a hash of the names) is replaced by a hash of the clean payload.
- tag 8, application blob links, and tag 10, bucket info (made from the application and engine
  names): dropped. Without links every pipeline replays under the one application info.
- tag 4, shader modules: the SPIR-V without debug information (`gpu_corpus.strip_spirv`: source
  file names, OpName, OpString...). The key stays: pipelines refer to modules by key and the
  replayer does not recompute it.
- every other string in every payload must be a 16-digit hex handle, an entry point `name`
  that is a plain identifier, or base64 `data`/`code` (specialization constants, a module in
  the JSON form); anything else refuses the whole file rather than guessing.
- tag 9, ray tracing pipelines (no Mali has them) and unknown tags refuse the file.

The clean database is written in a fixed order (tag, key), uncompressed with CRC32, so the same
capture always gives the same bytes and the same corpus hash. `fossilize-replay` reads it on the
PC (the shader-db container, 4.1) and on the console (4.13).
"""
from __future__ import annotations

import base64
import hashlib
import json
import re
import struct
import zlib
from dataclasses import dataclass, field

MAGIC = b"\x81FOSSILIZEDB"
FORMAT_VERSION = 6
MIN_FORMAT_VERSION = 5
HEADER_SIZE = 16
NAME_SIZE = 40
PAYLOAD_HEADER = struct.Struct("<4I")
RAW, DEFLATE = 1, 2

APPLICATION_INFO = 0
SAMPLER = 1
DESCRIPTOR_SET_LAYOUT = 2
PIPELINE_LAYOUT = 3
SHADER_MODULE = 4
RENDER_PASS = 5
GRAPHICS_PIPELINE = 6
COMPUTE_PIPELINE = 7
APPLICATION_BLOB_LINK = 8
RAYTRACING_PIPELINE = 9
BUCKET_INFO = 10
TAG_COUNT = 11

_DROPPED = frozenset({APPLICATION_BLOB_LINK, BUCKET_INFO})
_KEPT_JSON = frozenset({SAMPLER, DESCRIPTOR_SET_LAYOUT, PIPELINE_LAYOUT, RENDER_PASS,
                        GRAPHICS_PIPELINE, COMPUTE_PIPELINE})

_HEX_NAME_RE = re.compile(rb"^[0-9a-f]{40}$")
_HANDLE_RE = re.compile(r"^[0-9a-f]{16}$")
_FIELD_RE = re.compile(r"^[A-Za-z][A-Za-z0-9_]{0,63}$")
_IDENT_RE = re.compile(r"^[A-Za-z_][A-Za-z0-9_]{0,63}$")
_BASE64_RE = re.compile(r"^[A-Za-z0-9+/]*={0,2}$")
_APP_INFO_KEYS = frozenset({"version", "applicationInfo", "physicalDeviceFeatures"})


class FozError(ValueError):
    """A database that cannot be read or cleaned (the message never quotes its strings)."""


@dataclass(frozen=True)
class Entry:
    tag: int
    key: int
    payload: bytes  # decompressed


def read_foz(data: bytes) -> tuple[int, list[Entry]]:
    """(format version, entries in file order). Duplicated (tag, key): the first one wins."""
    if len(data) < HEADER_SIZE or data[:12] != MAGIC or data[12:15] != b"\0\0\0":
        raise FozError("foz: not a Fossilize database (header)")
    version = data[15]
    if not MIN_FORMAT_VERSION <= version <= FORMAT_VERSION:
        raise FozError(f"foz: format version {version} not in "
                       f"{MIN_FORMAT_VERSION}..{FORMAT_VERSION}")
    out: list[Entry] = []
    seen: set[tuple[int, int]] = set()
    o = HEADER_SIZE
    while len(data) - o >= NAME_SIZE + PAYLOAD_HEADER.size:
        name = data[o:o + NAME_SIZE]
        if not _HEX_NAME_RE.match(name):
            raise FozError("foz: entry name is not 40 lowercase hex digits")
        tag, key = int(name[8:24], 16), int(name[24:40], 16)
        stored, flags, crc, size = PAYLOAD_HEADER.unpack_from(data, o + NAME_SIZE)
        start = o + NAME_SIZE + PAYLOAD_HEADER.size
        if start + stored > len(data):
            break  # truncated last entry (the game ended while writing)
        blob = data[start:start + stored]
        o = start + stored
        if crc and zlib.crc32(blob) != crc:
            raise FozError("foz: CRC32 mismatch")
        if flags == RAW:
            payload = blob
        elif flags == DEFLATE:
            try:
                payload = zlib.decompress(blob)
            except zlib.error as e:
                raise FozError("foz: bad deflate payload") from e
        else:
            raise FozError(f"foz: unknown payload flags {flags}")
        if len(payload) != size:
            raise FozError("foz: payload size mismatch")
        if tag >= TAG_COUNT:
            raise FozError(f"foz: unknown resource tag {tag}")
        if (tag, key) in seen:
            continue
        seen.add((tag, key))
        out.append(Entry(tag, key, payload))
    return version, out


def write_foz(entries: list[Entry]) -> bytes:
    """Stream archive of `entries` in (tag, key) order, raw payloads with CRC32."""
    parts = [MAGIC, b"\0\0\0", bytes([FORMAT_VERSION])]
    for e in sorted(entries, key=lambda e: (e.tag, e.key)):
        parts.append(b"%024x%016x" % (e.tag, e.key))
        parts.append(PAYLOAD_HEADER.pack(len(e.payload), RAW, zlib.crc32(e.payload),
                                         len(e.payload)))
        parts.append(e.payload)
    return b"".join(parts)


# --- varint SPIR-V (varint.cpp) --------------------------------------------------------------

def decode_varint(buf: bytes, count: int) -> list[int]:
    words: list[int] = []
    o = 0
    for _ in range(count):
        w = shift = 0
        while True:
            if o >= len(buf) or shift >= 32:
                raise FozError("foz: bad varint SPIR-V")
            b = buf[o]
            o += 1
            w |= (b & 0x7F) << shift
            shift += 7
            if not b & 0x80:
                break
        if w > 0xFFFFFFFF:
            raise FozError("foz: bad varint SPIR-V")
        words.append(w)
    if o != len(buf):
        raise FozError("foz: varint SPIR-V size mismatch")
    return words


def encode_varint(words: list[int]) -> bytes:
    out = bytearray()
    for w in words:
        while True:
            if w < 0x80:
                out.append(w)
                break
            out.append(0x80 | (w & 0x7F))
            w >>= 7
    return bytes(out)


# --- the sanitizer ---------------------------------------------------------------------------

def _json(payload: bytes, what: str):
    try:
        return json.loads(payload.decode("utf-8"))
    except (UnicodeDecodeError, json.JSONDecodeError) as e:
        raise FozError(f"foz: {what} is not JSON") from e


def check_strings(obj, field_name: str | None = None, where: str = "foz") -> None:
    """Every string is a hex handle, an identifier `name`, or base64 `data`/`code`."""
    if isinstance(obj, dict):
        for k, v in obj.items():
            if not (_HANDLE_RE.match(k) or _FIELD_RE.match(k)):
                raise FozError(f"{where}: a field name is neither a handle nor an identifier")
            check_strings(v, k if _FIELD_RE.match(k) else field_name, f"{where}.{k}")
    elif isinstance(obj, list):
        for v in obj:
            check_strings(v, field_name, where)
    elif isinstance(obj, str):
        if _HANDLE_RE.match(obj):
            return
        if field_name == "name" and _IDENT_RE.match(obj):
            return
        if field_name in ("data", "code") and _BASE64_RE.match(obj):
            return
        raise FozError(f"{where}: a string value is not allowed in field {field_name!r} "
                       "(it could carry a name)")


def vk_version(major: int, minor: int) -> int:
    """VK_MAKE_API_VERSION(0, major, minor, 0)."""
    return (major << 22) | (minor << 12)


def cap_api_version(data: bytes, highest: int) -> bytes:
    """The database with the application info's `apiVersion` lowered to `highest` (a packed
    Vulkan version) when it asks for more. A game may ask for a newer version than the GPU has
    (PPSSPP on the R36S's PanVK, Vulkan 1.0: the driver runs it at 1.0), but fossilize-replay
    refuses a device below the recorded version; the replay copy is capped, the corpus file stays
    as captured. Everything else is written back as read."""
    _, entries = read_foz(data)
    out = []
    for e in entries:
        if e.tag == 0:
            doc = _json(e.payload, "application info")
            info = doc.get("applicationInfo") if isinstance(doc, dict) else None
            if isinstance(info, dict) and int(info.get("apiVersion", 0)) > highest:
                info["apiVersion"] = highest
                e = Entry(e.tag, e.key,
                          json.dumps(doc, separators=(",", ":"), sort_keys=True).encode())
        out.append(e)
    return write_foz(out)


def _clean_app_info(payload: bytes) -> bytes:
    doc = _json(payload, "application info")
    if not isinstance(doc, dict) or set(doc) - _APP_INFO_KEYS:
        raise FozError("foz: application info with unexpected fields")
    info = doc.get("applicationInfo") or {}
    if not isinstance(info, dict):
        raise FozError("foz: applicationInfo is not an object")
    clean_info = {"applicationVersion": 0, "engineVersion": 0,
                  "apiVersion": int(info.get("apiVersion", 0))} if info else {}
    features = doc.get("physicalDeviceFeatures") or {}
    check_strings(features, None, "foz.physicalDeviceFeatures")
    clean = {"version": doc.get("version", FORMAT_VERSION), "applicationInfo": clean_info,
             "physicalDeviceFeatures": features}
    return json.dumps(clean, separators=(",", ":"), sort_keys=True).encode()


@dataclass
class Module:
    key: int
    spirv: bytes            # little-endian, no debug information
    stages: list[str]


def _clean_module(entry: Entry, strip) -> tuple[bytes, Module]:
    head, sep, varint = entry.payload.partition(b"\0")
    doc = _json(head, "shader module")
    mods = doc.get("shaderModules") if isinstance(doc, dict) else None
    hexkey = "%016x" % entry.key
    if not isinstance(mods, dict) or list(mods) != [hexkey] or set(doc) != {"version",
                                                                           "shaderModules"}:
        raise FozError("foz: shader module entry must hold exactly its own module")
    m = mods[hexkey]
    if not isinstance(m, dict) or not isinstance(m.get("codeSize"), int) or m["codeSize"] % 4:
        raise FozError("foz: shader module without a valid codeSize")
    count = m["codeSize"] // 4
    if "varintOffset" in m and "varintSize" in m:
        if set(m) - {"varintOffset", "varintSize", "codeSize", "flags"} or not sep:
            raise FozError("foz: shader module with unexpected fields")
        off, size = m["varintOffset"], m["varintSize"]
        if off < 0 or off + size > len(varint):
            raise FozError("foz: varint SPIR-V overflows the payload")
        words = decode_varint(varint[off:off + size], count)
    elif "code" in m:
        if set(m) - {"code", "codeSize", "flags"} or not isinstance(m["code"], str):
            raise FozError("foz: shader module with unexpected fields")
        try:
            raw = base64.b64decode(m["code"], validate=True)
        except ValueError as e:
            raise FozError("foz: bad base64 SPIR-V") from e
        if len(raw) < m["codeSize"]:
            raise FozError("foz: base64 SPIR-V shorter than codeSize")
        words = list(struct.unpack("<%dI" % count, raw[:m["codeSize"]]))
    else:
        raise FozError("foz: shader module without code")
    flags = m.get("flags", 0)
    if not isinstance(flags, int):
        raise FozError("foz: shader module flags")
    spirv, stages = strip(struct.pack("<%dI" % count, *words))
    clean_words = list(struct.unpack("<%dI" % (len(spirv) // 4), spirv))
    enc = encode_varint(clean_words)
    head = json.dumps({"version": doc["version"], "shaderModules": {hexkey: {
        "varintOffset": 0, "varintSize": len(enc), "codeSize": len(spirv), "flags": flags}}},
        separators=(",", ":")).encode()
    return head + b"\0" + enc, Module(entry.key, spirv, stages)


@dataclass
class Sanitized:
    data: bytes                                   # the clean .foz
    modules: list[Module] = field(default_factory=list)
    graphics: int = 0
    compute: int = 0

    @property
    def sha256(self) -> str:
        return hashlib.sha256(self.data).hexdigest()


def sanitize(data: bytes) -> Sanitized:
    """The clean database of a captured .foz (rules in the module docstring)."""
    from lume_tool.gpu_corpus import CorpusError, strip_spirv

    def strip(spirv: bytes):
        try:
            return strip_spirv(spirv)
        except CorpusError as e:
            raise FozError(f"foz: shader module: {e}") from e

    _, entries = read_foz(data)
    out: dict[tuple[int, int], Entry] = {}
    res = Sanitized(b"")
    for e in entries:
        if e.tag in _DROPPED:
            continue
        if e.tag == RAYTRACING_PIPELINE:
            raise FozError("foz: ray tracing pipelines are not supported")
        if e.tag == APPLICATION_INFO:
            payload = _clean_app_info(e.payload)
            key = int(hashlib.sha256(payload).hexdigest()[:16], 16)
            out.setdefault((e.tag, key), Entry(e.tag, key, payload))
        elif e.tag == SHADER_MODULE:
            payload, module = _clean_module(e, strip)
            out[(e.tag, e.key)] = Entry(e.tag, e.key, payload)
            res.modules.append(module)
        elif e.tag in _KEPT_JSON:
            if b"\0" in e.payload:
                raise FozError("foz: binary data after a JSON payload")
            check_strings(_json(e.payload, "entry"))
            out[(e.tag, e.key)] = e
            res.graphics += e.tag == GRAPHICS_PIPELINE
            res.compute += e.tag == COMPUTE_PIPELINE
        else:  # pragma: no cover - read_foz refuses unknown tags
            raise FozError(f"foz: unexpected resource tag {e.tag}")
    res.data = write_foz(list(out.values()))
    res.modules.sort(key=lambda m: m.key)
    return res
