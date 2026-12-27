"""scripts/guardrail.py: output saved with `>` inside the scratch folders asks nothing
(commands.redirect_free).

The user asked (2026-12-27) for the night tests to run without a prompt. Everything else keeps
asking: another folder, a path that escapes with `..`, a symlink that points outside, a target that
the shell expands, and every command that asks by itself.
"""

import importlib.util
import os

import pytest

from lume_tool.paths import REPO_ROOT

spec = importlib.util.spec_from_file_location("guardrail", REPO_ROOT / "scripts/guardrail.py")
guardrail = importlib.util.module_from_spec(spec)
spec.loader.exec_module(guardrail)
POLICY = guardrail.load_policy()


@pytest.fixture(autouse=True)
def scratch():
    (REPO_ROOT / "cache" / "tmp").mkdir(parents=True, exist_ok=True)


def cmd(c):
    return guardrail.evaluate_shell_command(c, POLICY)[0]


@pytest.mark.parametrize("c", [
    ".venv/bin/python x.py > cache/tmp/x.log",
    ".venv/bin/python x.py > cache/tmp/x.log 2>&1",
    ".venv/bin/python x.py >> cache/tmp/x.log",
    f"rg x docs > {REPO_ROOT}/cache/tmp/x.log",
    ".venv/bin/python x.py > cache/tmp/x.log 2>&1; tail -n 3 cache/tmp/x.log",
])
def test_the_scratch_folder_asks_nothing(c):
    assert cmd(c) == "allow"


@pytest.mark.parametrize("c", [
    "rg x docs > docs/LOGS.md",
    "rg x docs > policy.toml",
    "rg x docs > .cache/x",
    "rg x docs > cache",
    "rg x docs > cache/../policy.toml",
    "rg x docs > /tmp/x",
    "rg x docs > cache/tmp/x > docs/y",
    "rg x docs > cache/tmp/*",
    "rg x docs &> cache/tmp/x",
    "sudo ls > cache/tmp/x",
    "git push > cache/tmp/x",
    "sh script > cache/tmp/x",
    "rm docs/x > cache/tmp/x",
])
def test_the_rest_still_asks_or_is_refused(c):
    assert cmd(c) in ("ask", "deny")


def test_a_link_that_points_outside_asks(tmp_path):
    link = REPO_ROOT / "cache" / "tmp" / f"guardrail-redirect-{os.getpid()}"
    link.symlink_to(tmp_path / "outside")
    try:
        assert cmd(f"rg x docs > cache/tmp/{link.name}") == "ask"
    finally:
        link.unlink()
