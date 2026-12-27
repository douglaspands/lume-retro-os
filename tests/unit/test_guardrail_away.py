"""scripts/guardrail.py: the away mode. With nobody at the PC a question is a refusal, never a wait."""

import importlib.util
import json
import os
import subprocess
import sys
import time

import pytest

from lume_tool.paths import REPO_ROOT

spec = importlib.util.spec_from_file_location("guardrail", REPO_ROOT / "scripts/guardrail.py")
guardrail = importlib.util.module_from_spec(spec)
spec.loader.exec_module(guardrail)
POLICY = guardrail.load_policy()


def mark(root, hours_old=0.0):
    f = root / guardrail.AWAY_FILE
    f.parent.mkdir(parents=True, exist_ok=True)
    f.touch()
    os.utime(f, (time.time() - hours_old * 3600,) * 2)


def test_the_mark_counts_while_it_is_recent(tmp_path):
    assert not guardrail.user_is_away(POLICY, tmp_path)
    mark(tmp_path)
    assert guardrail.user_is_away(POLICY, tmp_path)
    mark(tmp_path, POLICY["away"]["max_hours"] + 1)
    assert not guardrail.user_is_away(POLICY, tmp_path)


def test_a_worktree_follows_the_main_checkout(tmp_path):
    tree = tmp_path / "out/worktrees/change/1.1"
    tree.mkdir(parents=True)
    mark(tmp_path)
    assert guardrail.user_is_away(POLICY, tree)
    other = tmp_path / "out/other"
    other.mkdir()
    assert not guardrail.user_is_away(POLICY, other)


@pytest.mark.parametrize("command", ["ls aports | xargs -n1 basename", "git push", "sudo ls", "rm docs/LOGS.md"])
def test_what_asks_is_refused_and_says_why(command):
    decision, reason = guardrail.evaluate_shell_command(command, POLICY)
    assert decision == "ask"
    assert guardrail.answer_for_away(decision, reason, False) == ("ask", reason)
    decision, reason = guardrail.answer_for_away(decision, reason, True)
    assert decision == "deny" and guardrail.rule_of(reason) == "away"


@pytest.mark.parametrize("decision", ["allow", "defer", "deny"])
def test_the_rest_is_as_it_was(decision):
    assert guardrail.answer_for_away(decision, "x", True) == (decision, "x")


def test_the_hook_answers_with_the_mode_on(tmp_path):
    (tmp_path / "scripts").mkdir()
    (tmp_path / "scripts/guardrail.py").write_text((REPO_ROOT / "scripts/guardrail.py").read_text())
    (tmp_path / "policy.toml").write_text((REPO_ROOT / "policy.toml").read_text())

    def hook():
        request = {"hook_event_name": "PreToolUse", "tool_name": "Bash", "cwd": str(tmp_path),
                   "tool_input": {"command": "ls | xargs -n1 basename"}}
        r = subprocess.run([sys.executable, str(tmp_path / "scripts/guardrail.py")], input=json.dumps(request),
                           capture_output=True, text=True, check=True)
        return json.loads(r.stdout)["hookSpecificOutput"]["permissionDecision"]

    assert hook() == "ask"
    mark(tmp_path)
    assert hook() == "deny"
