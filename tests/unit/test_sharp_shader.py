"""picture-smoothing 1.2: the "Sharp" presets, without a container. The pictures drawn by the real
shaders and the compilers of both GPUs are in tests/sharp/sharp_test.py."""
from __future__ import annotations

import pytest

np = pytest.importorskip("numpy")

from tests.sharp import model  # noqa: E402


@pytest.mark.parametrize("path", [model.ONE_PASS, model.TWO_PASS], ids=lambda p: p.name)
def test_preset_is_complete_and_ignores_video_smooth(path):
    keys = model.preset(path)
    for i in range(int(keys["shaders"])):
        assert (model.SHADERS / keys[f"shader{i}"]).is_file()
        assert keys[f"filter_linear{i}"] in ("true", "false")
    for name in filter(None, keys.get("textures", "").split(";")):
        assert (model.SHADERS / keys[name]).is_file()
        assert keys[f"{name}_linear"] == "true" and keys[f"{name}_wrap_mode"] == "repeat"


def test_one_pass_needs_no_buffer():
    # a scale on the last pass would make RetroArch draw it to a buffer first
    assert not [k for k in model.preset(model.ONE_PASS) if k.startswith("scale")]


def test_wave_picture():
    assert (model.read_png(model.SHADERS / "lume-sharp-wave.png") == model.wave_pixels()).all()


def test_exact_picture():
    px = np.array([[[0.0] * 3, [240.0] * 3]])
    # 2 pixels on 5: the middle one is half of each; twice the size: the plain picture
    assert model.exact(px, (5, 1))[0, :, 0].tolist() == [0, 0, 120, 240, 240]
    assert model.exact(px, (4, 1))[0, :, 0].tolist() == [0, 0, 240, 240]


@pytest.mark.parametrize("source,texture,size", [((384, 224), 512, (640, 480)), ((256, 224), 512, (640, 480)),
                                                 ((240, 160), 256, (640, 427)), ((224, 144), 256, (640, 411)),
                                                 ((320, 224), 512, (640, 480)), ((320, 240), 512, (640, 480))])
def test_one_pass_in_16_bit_floats(source, texture, size):
    y, x = np.mgrid[:source[1], :source[0]]
    dots = np.repeat((((x + y) % 2) * 255.0)[..., None], 3, 2)
    error = np.abs(model.mali_one_pass(dots, size, texture) - np.rint(model.exact(dots, size)))
    assert error.max() <= 2
