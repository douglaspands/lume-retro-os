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
    assert {r for r, _ in res.skipped} == {"vulkan/capture.1234.0.foz", "notes.txt"}
    assert res.refused == []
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
    {"schema_version": 2, "shader": []},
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
