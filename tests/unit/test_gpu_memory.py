"""tests/device/gpu_memory.py: how the fdinfo readings become memory per program."""
import importlib.util
import sys

import pytest

from lume_tool.paths import REPO_ROOT


@pytest.fixture(scope="module")
def memory():
    sys.path.insert(0, str(REPO_ROOT / "tests/device"))
    spec = importlib.util.spec_from_file_location("gpu_memory", REPO_ROOT / "tests/device/gpu_memory.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def test_a_client_with_two_descriptors_counts_once(memory):
    text = "GPU 10 3 2048 512 lume-ui\nGPU 10 3 2048 512 lume-ui\nAVAILABLE 300000\n"
    assert memory.parse(text) == {"lume-ui": (2048, 512)}


def test_two_clients_of_a_program_add_up(memory):
    text = "GPU 10 3 2048 512 retroarch\nGPU 10 4 1024 0 retroarch\nGPU 11 5 100 0 lume-ui\n"
    assert memory.parse(text) == {"retroarch": (3072, 512), "lume-ui": (100, 0)}


def test_available_memory(memory):
    assert memory.available("GPU 1 1 1 1 x\nAVAILABLE 300000\n") == 300000
    assert memory.available("") == 0
