"""Tarefa 2.2: os cores locais carregam no RetroArch (x86_64), sem conteúdo."""

import shutil
import subprocess

import pytest

from lume_tool.container import ALPINE_VERSION
from lume_tool.packages import keys_dir, repo_dir
from lume_tool.paths import REPO_ROOT, out_dir
from lume_tool.targets import get_target

pytestmark = [
    pytest.mark.skipif(shutil.which("podman") is None, reason="sem podman"),
    pytest.mark.skipif(not repo_dir(get_target("vm")).exists(), reason="sem out/repo/x86_64"),
]


def test_local_cores_load():
    r = subprocess.run(
        ["podman", "run", "--rm",
         "-v", f"{out_dir() / 'repo'}:/repo:z", "-v", f"{keys_dir()}:/keys:z",
         "-v", f"{REPO_ROOT / 'tests/cores'}:/t:z,ro",
         f"docker.io/library/alpine:{ALPINE_VERSION}", "sh", "/t/load_cores.sh"],
        capture_output=True, text=True,
    )
    print(r.stdout)
    assert r.returncode == 0, r.stdout + r.stderr
    # 5 local cores of the catalog + the 3 fbalpha2012_* (catalog-arcade-sega) + mednafen_pce_fast
    # (game-experience-tuning D8) + the 3 alternative arcade cores (game-experience-tuning 10)
    # + the _lume builds of the N64 and PSP cores (psp-n64-portmaster 2.4; two N64 cores, one per
    # console through core_by_arch)
    assert r.stdout.count("PASS") == 15
