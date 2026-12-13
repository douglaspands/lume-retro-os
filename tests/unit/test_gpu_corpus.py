"""Shader corpus import of lume-gpu (task 4.2): hash, duplicates, manifest without game names."""
from __future__ import annotations

import hashlib
import struct
import tomllib

import pytest

from lume_tool import gpu_corpus as gc
from lume_tool.bench_formats import check_no_names

SECRET = "SuperSecretQuest"  # stands for a game name a capture might carry

SHADER_TEST = f"""[require]
GLSL ES >= 1.00
# shader_test comment: {SECRET}

[vertex shader]
// {SECRET} vertex shader, /home/user/roms/{SECRET}.iso
#line 12
attribute vec4 pos;   /* by the {SECRET} team
   multi-line comment */
void main()
{{
    gl_Position = pos;  // trailing
}}

[fragment shader]
precision mediump float;
uniform sampler2D tex;
varying vec2 uv;
void main() {{ gl_FragColor = texture2D(tex, uv.yx); }}
"""


def _same_program_other_text() -> str:
    """The same program as SHADER_TEST with other comments, spacing and CRLF line endings."""
    return (
        "[require]\r\nGLSL ES >= 1.00\r\n\r\n[vertex shader]\r\n"
        "attribute   vec4 pos;\r\n// other comment\r\nvoid main()\r\n{\r\n\tgl_Position = pos;\r\n}\r\n"
        "[fragment shader]\r\nprecision mediump float;\r\nuniform sampler2D tex;\r\n"
        "varying vec2 uv;\r\nvoid main() { gl_FragColor = texture2D(tex, uv.yx); } /* x */\r\n"
    )


def _spv_str(s: str) -> list[int]:
    b = s.encode() + b"\0"
    b += b"\0" * (-len(b) % 4)
    return list(struct.unpack("<%dI" % (len(b) // 4), b))


def _inst(op: int, *operands: int) -> list[int]:
    return [((len(operands) + 1) << 16) | op, *operands]


def _spirv(debug: bool, model: int = 4, entry: str = "main", fmt: str = "<") -> bytes:
    words = [0x07230203, 0x00010000, 0, 10, 0]
    words += _inst(17, 1)  # OpCapability Shader
    words += _inst(14, 0, 1)  # OpMemoryModel Logical GLSL450
    words += _inst(15, model, 1, *_spv_str(entry))  # OpEntryPoint
    if debug:
        words += _inst(7, 2, *_spv_str(f"/home/user/{SECRET}/shader.frag"))  # OpString
        words += _inst(3, 2, 450, 2)  # OpSource GLSL 450 file %2
        words += _inst(5, 1, *_spv_str(SECRET))  # OpName
        words += _inst(8, 2, 3, 4)  # OpLine
    words += _inst(19, 3)  # OpTypeVoid
    return struct.pack(fmt + "%dI" % len(words), *words)


def _run(tmp_path, src, **kw):
    kw.setdefault("origin", "core")
    kw.setdefault("cls", "psp")
    kw.setdefault("core", None)
    return gc.import_dir(src, store=tmp_path / "store", manifest=tmp_path / "docs/corpus-manifest.toml", **kw)


def test_normalization_strips_names_comments_and_line_directives():
    text, stages = gc.normalize_shader_test(SHADER_TEST)
    assert stages == ["vertex", "fragment"]
    assert SECRET not in text and "/home" not in text and "#line" not in text
    assert text.startswith("[require]\nGLSL ES >= 1.00\n\n[vertex shader]\nattribute vec4 pos;\n")
    assert "gl_Position = pos;" in text and "texture2D(tex, uv.yx)" in text


def test_hash_ignores_comments_spacing_and_line_endings():
    a, _ = gc.normalize_shader_test(SHADER_TEST)
    b, _ = gc.normalize_shader_test(_same_program_other_text())
    assert a == b
    c, _ = gc.normalize_shader_test(SHADER_TEST.replace("uv.yx", "uv.xy"))
    assert c != a


@pytest.mark.parametrize("bad", [
    '[vertex shader]\n#include "game/common.glsl"\nvoid main(){}\n',
    '[vertex shader]\n#pragma name("Quest")\nvoid main(){}\n',
    "[vertex shader]\nvoid main(){ float café = 1.0; }\n",
    "[require]\nGLSL ES >= 1.00\n",  # no shader section
    "[vertex shader]\nvoid main(){}\n[test]\ndraw rect -1 -1 2 2\n",  # unexpected section
    "junk before\n[vertex shader]\nvoid main(){}\n",
])
def test_normalization_refuses_what_it_cannot_clean(bad):
    with pytest.raises(gc.CorpusError):
        gc.normalize_shader_test(bad)


def test_spirv_debug_info_is_stripped_and_hash_is_stable():
    clean, stages = gc.strip_spirv(_spirv(debug=False))
    dirty, stages2 = gc.strip_spirv(_spirv(debug=True))
    assert stages == stages2 == ["fragment"]
    assert clean == dirty
    assert SECRET.encode() not in dirty and b"/home" not in dirty
    # a big-endian module gives the same little-endian bytes
    assert gc.strip_spirv(_spirv(debug=True, fmt=">"))[0] == clean


@pytest.mark.parametrize("data", [
    b"\0" * 8,
    b"\x01\x02\x03\x04" * 6,
    _spirv(debug=False, entry="main with space"),
    _spirv(debug=False, model=99),
    _spirv(debug=False)[:-2],
])
def test_spirv_refuses_bad_modules(data):
    with pytest.raises(gc.CorpusError):
        gc.strip_spirv(data)


def test_import_names_by_hash_dedupes_and_writes_a_clean_manifest(tmp_path):
    src = tmp_path / "capture"
    (src / "gles").mkdir(parents=True)
    (src / "vulkan").mkdir()
    (src / "gles/3.shader_test").write_text(SHADER_TEST)
    (src / "gles/3-1.shader_test").write_text(_same_program_other_text())  # relinked: same
    (src / "vulkan/a.spv").write_bytes(_spirv(debug=True))
    (src / "vulkan/capture.1234.0.foz").write_bytes(b"\x81FOSSILIZEDB")
    (src / "notes.txt").write_text(SECRET)
    res = _run(tmp_path, src, core="ppsspp_libretro")

    gles, _ = gc.normalize_shader_test(SHADER_TEST)
    h_gles = hashlib.sha256(gles.encode()).hexdigest()
    h_spv = hashlib.sha256(gc.strip_spirv(_spirv(debug=False))[0]).hexdigest()
    assert sorted(res.added) == sorted([h_gles, h_spv])
    assert res.duplicates == [h_gles]
    assert {r for r, _ in res.skipped} == {"notes.txt"}
    # a .foz is read now (4.11): a bare header is not a database
    assert [r for r, _ in res.refused] == ["vulkan/capture.1234.0.foz"]
    stored = sorted(p.relative_to(tmp_path / "store").as_posix() for p in (tmp_path / "store").rglob("*"))
    assert stored == sorted(["gles", "vulkan", f"gles/{h_gles}.shader_test", f"vulkan/{h_spv}.spv"])
    assert (tmp_path / f"store/gles/{h_gles}.shader_test").read_text() == gles

    text = (tmp_path / "docs/corpus-manifest.toml").read_text()
    assert SECRET not in text and "/" not in text.split("\n", 2)[2] and "capture" not in text
    data = tomllib.loads(text)
    check_no_names(data)
    entries = {e["hash"]: e for e in data["shader"]}
    assert entries[h_gles] == {"hash": h_gles, "api": "gles", "stages": ["vertex", "fragment"],
                               "uses": [{"origin": "core", "class": "psp", "core": "ppsspp_libretro"}]}
    assert entries[h_spv]["api"] == "vulkan" and entries[h_spv]["stages"] == ["fragment"]


def test_reimport_adds_new_uses_and_keeps_one_entry_per_hash(tmp_path):
    src = tmp_path / "capture"
    src.mkdir()
    (src / "1.shader_test").write_text(SHADER_TEST)
    first = _run(tmp_path, src)
    again = _run(tmp_path, src)
    assert again.added == [] and again.duplicates == first.added
    _run(tmp_path, src, origin="ui", cls="shaders")
    shaders = gc.load_manifest(tmp_path / "docs/corpus-manifest.toml")
    assert len(shaders) == 1
    (s,) = shaders.values()
    assert s.uses == [{"origin": "core", "class": "psp"}, {"origin": "ui", "class": "shaders"}]


def test_refused_file_is_reported_and_not_stored(tmp_path):
    src = tmp_path / "capture"
    src.mkdir()
    (src / "1.shader_test").write_text('[fragment shader]\n#include "x"\nvoid main(){}\n')
    res = _run(tmp_path, src)
    assert res.added == [] and [r for r, _ in res.refused] == ["1.shader_test"]
    assert not (tmp_path / "store").exists()


@pytest.mark.parametrize("kw", [
    {"origin": "game"},
    {"cls": "snes"},
    {"origin": "port", "core": "mgba"},
    {"core": "My Core"},
])
def test_bad_annotations_are_refused(tmp_path, kw):
    (tmp_path / "capture").mkdir()
    with pytest.raises(gc.CorpusError):
        _run(tmp_path, tmp_path / "capture", **kw)


@pytest.mark.parametrize("bad", [
    {"schema_version": 1, "shader": [{"hash": "a" * 64, "api": "gles", "stages": ["vertex"],
                                      "uses": [{"origin": "core", "class": "psp"}], "game": "x"}]},
    {"schema_version": 1, "shader": [{"hash": "a" * 64, "api": "gles", "stages": ["vertex"],
                                      "uses": [{"origin": "core", "class": "psp", "core": "x.iso"}]}]},
    {"schema_version": 1, "shader": [{"hash": "abc", "api": "gles", "stages": ["vertex"],
                                      "uses": [{"origin": "core", "class": "psp"}]}]},
    {"schema_version": 3, "shader": []},
    {"schema_version": 1, "shader": [], "foz": []},  # foz only from schema 2
])
def test_manifest_loader_refuses_names_and_bad_fields(bad):
    with pytest.raises(gc.CorpusError):
        gc.parse_manifest(bad)


def test_capture_switch_scripts():
    on = gc.capture_on_script("/run/lume/gpu-capture.d")
    assert "mkdir -p /run/lume/gpu-capture.d/gles /run/lume/gpu-capture.d/vulkan" in on
    assert "chown -R game /run/lume/gpu-capture.d" in on
    assert on.rstrip().endswith("mv -f /run/lume/gpu-capture.tmp /run/lume/gpu-capture")
    assert gc.capture_off_script() == "rm -f /run/lume/gpu-capture\n"
    for bad in ("relative", "/a/../b", "/a b", "/"):
        with pytest.raises(gc.CorpusError):
            gc.capture_on_script(bad)


def test_cli_imports_into_the_given_store(tmp_path, capsys):
    from lume_tool import cli

    src = tmp_path / "capture"
    src.mkdir()
    (src / "1.shader_test").write_text(SHADER_TEST)
    rc = cli.main(["gpu", "corpus", "import", str(src), "--origin", "core", "--class", "n64",
                   "--core", "parallel_n64", "--store", str(tmp_path / "store"),
                   "--manifest", str(tmp_path / "m.toml")])
    assert rc == 0
    assert "1 new" in capsys.readouterr().out
    assert len(gc.load_manifest(tmp_path / "m.toml")) == 1


# --- lume-gpu 4.11: Fossilize databases (.foz) ---

import json  # noqa: E402
import zlib  # noqa: E402

from lume_tool import gpu_foz as gf  # noqa: E402

ENGINE = "SecretEngine"
MODULE_KEY = 0x1122334455667788
LAYOUT_KEY = 0xAA
PIPE_KEY = 0xBB


def _foz_entry(tag: int, key: int, payload: bytes, deflate: bool = False, crc: bool = True) -> bytes:
    stored = zlib.compress(payload) if deflate else payload
    head = struct.pack("<4I", len(stored), 2 if deflate else 1, zlib.crc32(stored) if crc else 0,
                       len(payload))
    return b"%024x%016x" % (tag, key) + head + stored


def _foz(entries: list[bytes], version: int = 6) -> bytes:
    return b"\x81FOSSILIZEDB\0\0\0" + bytes([version]) + b"".join(entries)


def _js(doc) -> bytes:
    return json.dumps(doc).encode()


def _module_payload(spirv: bytes, key: int = MODULE_KEY) -> bytes:
    words = list(struct.unpack("<%dI" % (len(spirv) // 4), spirv))
    enc = gf.encode_varint(words)
    head = _js({"version": 6, "shaderModules": {"%016x" % key: {
        "varintOffset": 0, "varintSize": len(enc), "codeSize": len(spirv), "flags": 0}}})
    return head + b"\0" + enc


def _pipeline(extra: dict | None = None) -> bytes:
    p = {"flags": 0, "layout": "%016x" % LAYOUT_KEY, "renderPass": "0" * 16,
         "basePipelineHandle": "0" * 16, "basePipelineIndex": -1,
         "rasterizationState": {"lineWidth": 1.0, "cullMode": 0},
         "stages": [{"flags": 0, "stage": 16, "module": "%016x" % MODULE_KEY, "name": "main",
                     "specializationInfo": {"dataSize": 4, "data": "AAAAAA==",
                                            "mapEntries": [{"constantID": 0, "offset": 0,
                                                            "size": 4}]}}]}
    p.update(extra or {})
    return _js({"version": 6, "graphicsPipelines": {"%016x" % PIPE_KEY: p}})


def _captured_foz(deflate: bool = False, reverse: bool = False) -> bytes:
    """What the layer writes for one game: names in the application info, the bucket and the
    module's debug information; links of the application to each object."""
    entries = [
        _foz_entry(0, 0xDEADBEEF, _js({"version": 6, "applicationInfo": {
            "applicationName": SECRET, "engineName": ENGINE, "applicationVersion": 7,
            "engineVersion": 3, "apiVersion": 4198400},
            "physicalDeviceFeatures": {"robustBufferAccess": 0}}), deflate),
        _foz_entry(10, 0x10, f'{{"applicationName":"{SECRET}"}}'.encode(), deflate),
        _foz_entry(3, LAYOUT_KEY, _js({"version": 6, "pipelineLayouts": {"%016x" % LAYOUT_KEY: {
            "flags": 0, "setLayouts": [], "pushConstantRanges": []}}}), deflate),
        _foz_entry(4, MODULE_KEY, _module_payload(_spirv(debug=True)), deflate),
        _foz_entry(8, 0x88, _js({"version": 6, "link": {"application": "%016x" % 0xDEADBEEF,
                                                       "tag": 6, "hash": "%016x" % PIPE_KEY}}),
                   deflate),
        _foz_entry(6, PIPE_KEY, _pipeline(), deflate),
    ]
    return _foz(entries[::-1] if reverse else entries)


def test_foz_sanitize_removes_the_program_name_and_debug_info():
    raw = _captured_foz()
    assert SECRET.encode() in raw and ENGINE.encode() in raw
    clean = gf.sanitize(raw)
    assert SECRET.encode() not in clean.data and ENGINE.encode() not in clean.data
    assert b"/home" not in clean.data
    version, entries = gf.read_foz(clean.data)
    assert version == 6
    by_tag = {e.tag: e for e in entries}
    # the application links and the bucket are gone; the rest stays, in (tag, key) order
    assert [e.tag for e in entries] == [0, 3, 4, 6]
    app = json.loads(by_tag[0].payload)
    assert app == {"version": 6, "applicationInfo": {"applicationVersion": 0, "engineVersion": 0,
                                                     "apiVersion": 4198400},
                   "physicalDeviceFeatures": {"robustBufferAccess": 0}}
    assert by_tag[0].key != 0xDEADBEEF  # the old key was a hash of the names
    # the pipeline is unchanged and still points at the module key
    assert by_tag[6].payload == _pipeline() and by_tag[4].key == MODULE_KEY
    # the module is the SPIR-V without debug information, varint encoded
    head, _, enc = by_tag[4].payload.partition(b"\0")
    meta = json.loads(head)["shaderModules"]["%016x" % MODULE_KEY]
    stripped = gc.strip_spirv(_spirv(debug=False))[0]
    words = gf.decode_varint(enc, meta["codeSize"] // 4)
    assert struct.pack("<%dI" % len(words), *words) == stripped
    assert [(m.key, m.spirv, m.stages) for m in clean.modules] == [(MODULE_KEY, stripped,
                                                                   ["fragment"])]
    assert (clean.graphics, clean.compute) == (1, 0)


def test_cap_api_version_lowers_only_the_application_info():
    """The replay copy for a Vulkan 1.0 GPU (PanVK on the Mali-G31): fossilize-replay refuses a
    device below the recorded apiVersion (4198400 = 1.1), so the copy asks for 1.0; the
    pipelines, modules and layouts stay byte for byte, and a lower version is left alone."""
    clean = gf.sanitize(_captured_foz()).data
    capped = gf.cap_api_version(clean, gf.vk_version(1, 0))
    before = {(e.tag, e.key): e.payload for e in gf.read_foz(clean)[1]}
    after = {(e.tag, e.key): e.payload for e in gf.read_foz(capped)[1]}
    assert before.keys() == after.keys()
    app_key = next(k for k in before if k[0] == 0)
    assert json.loads(after[app_key])["applicationInfo"]["apiVersion"] == 1 << 22
    assert all(before[k] == after[k] for k in before if k[0] != 0)
    assert gf.cap_api_version(clean, gf.vk_version(1, 3)) == clean
    assert gf.vk_version(1, 1) == 4198400


def test_foz_sanitize_is_deterministic():
    a = gf.sanitize(_captured_foz())
    b = gf.sanitize(_captured_foz(deflate=True, reverse=True))
    assert a.data == b.data and a.sha256 == b.sha256
    # sanitizing a clean database changes nothing
    assert gf.sanitize(a.data).data == a.data


def test_foz_reader_ignores_a_truncated_last_entry_and_duplicates():
    whole = _captured_foz()
    extra = _foz_entry(6, PIPE_KEY + 1, _pipeline())
    # a second copy of the pipeline (ignored), then a cut entry (the game ended mid-write)
    data = whole + _foz_entry(6, PIPE_KEY, b"{}") + extra[:len(extra) - 5]
    _, entries = gf.read_foz(data)
    assert len(entries) == 6
    assert [e.payload for e in entries if e.tag == 6] == [_pipeline()]


@pytest.mark.parametrize("bad", [
    _foz([_foz_entry(6, PIPE_KEY, _pipeline({"debugName": SECRET}))]),  # unknown string field
    _foz([_foz_entry(6, PIPE_KEY, _pipeline({"name": f"{SECRET} pass"}))]),  # not an identifier
    _foz([_foz_entry(9, 1, b'{"version":6}')]),  # ray tracing pipeline
    _foz([_foz_entry(11, 1, b"{}")]),  # unknown tag
    _foz([_foz_entry(6, PIPE_KEY, _pipeline())[:56] + b"X" + _pipeline()[1:]]),  # bad CRC
    _foz([_foz_entry(4, MODULE_KEY, _module_payload(_spirv(debug=False, entry="main with space")))]),
    _foz([_foz_entry(4, MODULE_KEY + 1, _module_payload(_spirv(debug=False)))]),  # key mismatch
    _foz([b"Z" * 40 + b"\0" * 16]),  # entry name not hex
    _foz([], version=4),
    b"\x81FOSSILIZEDB",
])
def test_foz_sanitize_refuses_what_it_cannot_clean(bad):
    with pytest.raises(gf.FozError) as e:
        gf.sanitize(bad)
    assert SECRET not in str(e.value)


def test_varint_roundtrip():
    words = [0, 1, 127, 128, 16383, 16384, (1 << 21) - 1, 1 << 21, (1 << 28) - 1, 1 << 28,
             0xFFFFFFFF]
    enc = gf.encode_varint(words)
    assert gf.decode_varint(enc, len(words)) == words
    with pytest.raises(gf.FozError):
        gf.decode_varint(enc + b"\0", len(words))
    with pytest.raises(gf.FozError):
        gf.decode_varint(b"\x80\x80\x80\x80\x80\x01", 1)


def test_import_foz_stores_the_clean_database_and_its_modules(tmp_path):
    src = tmp_path / "capture"
    (src / "vulkan").mkdir(parents=True)
    (src / "vulkan/capture.0011223344556677.1.foz").write_bytes(_captured_foz())
    (src / "vulkan/b.spv").write_bytes(_spirv(debug=True))  # the same module, also as SPIR-V
    res = _run(tmp_path, src, origin="ppsspp", cls="psp")
    clean = gf.sanitize(_captured_foz())
    h_spv = hashlib.sha256(gc.strip_spirv(_spirv(debug=False))[0]).hexdigest()
    assert res.added == [h_spv] and res.duplicates == [h_spv]
    assert res.foz_added == [clean.sha256] and res.refused == []
    store = tmp_path / "store/vulkan"
    assert (store / f"{clean.sha256}.foz").read_bytes() == clean.data
    assert (store / f"{h_spv}.spv").is_file()
    text = (tmp_path / "docs/corpus-manifest.toml").read_text()
    assert SECRET not in text and ENGINE not in text and "capture" not in text
    data = tomllib.loads(text)
    check_no_names(data)
    assert data["schema_version"] == 2
    assert data["foz"] == [{"hash": clean.sha256, "modules": [h_spv], "graphics": 1,
                            "compute": 0, "uses": [{"origin": "ppsspp", "class": "psp"}]}]
    # the same capture again: one database, the new use added to it
    again = _run(tmp_path, src, origin="core", cls="psp", core="ppsspp_libretro")
    assert again.foz_added == [] and again.foz_duplicates == [clean.sha256]
    m = gc.load_manifest_full(tmp_path / "docs/corpus-manifest.toml")
    assert len(m.foz) == 1 and len(m.foz[clean.sha256].uses) == 2


def test_import_foz_with_modules_only_keeps_the_modules(tmp_path):
    src = tmp_path / "capture"
    src.mkdir()
    (src / "c.foz").write_bytes(_foz([_foz_entry(4, MODULE_KEY,
                                                 _module_payload(_spirv(debug=True)))]))
    res = _run(tmp_path, src)
    assert len(res.added) == 1 and res.foz_added == []
    assert not list((tmp_path / "store/vulkan").glob("*.foz"))


def test_refused_foz_stores_nothing(tmp_path):
    src = tmp_path / "capture"
    src.mkdir()
    (src / "c.foz").write_bytes(_foz([
        _foz_entry(4, MODULE_KEY, _module_payload(_spirv(debug=True))),
        _foz_entry(6, PIPE_KEY, _pipeline({"debugName": SECRET}))]))
    res = _run(tmp_path, src)
    assert res.added == [] and [r for r, _ in res.refused] == ["c.foz"]
    assert SECRET not in res.refused[0][1]
    assert not (tmp_path / "store").exists()


@pytest.mark.parametrize("bad_foz", [
    {"hash": "b" * 64, "modules": ["c" * 64], "graphics": 1, "compute": 0,  # unknown module
     "uses": [{"origin": "core", "class": "psp"}]},
    {"hash": "b" * 64, "modules": [], "graphics": 0, "compute": 0,  # nothing to replay
     "uses": [{"origin": "core", "class": "psp"}]},
    {"hash": "b" * 64, "modules": [], "graphics": 1, "compute": 0, "game": "x",
     "uses": [{"origin": "core", "class": "psp"}]},
])
def test_manifest_loader_refuses_bad_foz_entries(bad_foz):
    with pytest.raises(gc.CorpusError):
        gc.parse_manifest_full({"schema_version": 2, "shader": [], "foz": [bad_foz]})


class _FakeRemote:
    def __init__(self, board: str = "r36s"):
        self.board, self.calls = board, []

    def run(self, cmd, stdin=None):
        self.calls.append(cmd)
        if cmd.startswith("cat /etc/lume/board"):
            return self.board + "\n"
        if cmd.startswith("test -f"):
            return "ok\n"
        return ""


def test_layer_install_unpacks_the_package_on_the_r36s_card():
    class Pkg:
        name, version, files = "fossilize", "0_git20260924-r0", ["usr/lib/x.so"]

    r = _FakeRemote()
    v = gc.layer_install(r, out=lambda *_: None, find=lambda n, a: (n, a) == ("fossilize", "aarch64")
                         and Pkg(), tar_of=lambda p: "pkg.tar")
    assert v == "0_git20260924-r0"
    assert "rm -rf /storage/.lume-gpu/fossilize/root && mkdir -p /storage/.lume-gpu/fossilize/root" in r.calls
    assert "tar -xof - -C /storage/.lume-gpu/fossilize/root" in r.calls
    assert ("test -f /storage/.lume-gpu/fossilize/root/usr/share/vulkan/implicit_layer.d/"
            "VkLayer_fossilize.json && echo ok || true") in r.calls
    r = _FakeRemote()
    assert gc.layer_install(r, remove=True, out=lambda *_: None) is None
    assert "rm -rf /storage/.lume-gpu/fossilize" in r.calls
    # the GA36 has no Vulkan
    with pytest.raises(gc.CorpusError):
        gc.layer_install(_FakeRemote("ga36"), out=lambda *_: None)


def test_layer_dir_matches_lume_run():
    from lume_tool.paths import REPO_ROOT

    rs = (REPO_ROOT / "lume/lume-run/src/gameenv.rs").read_text()
    assert f'"{gc.LAYER_DIR}/{gc.LAYER_MANIFEST_DIR}"' in rs
