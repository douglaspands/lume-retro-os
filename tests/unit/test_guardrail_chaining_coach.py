"""scripts/guardrail.py: the chaining deny teaches with the command itself (M-33).

`ctx evaluate` (2026-11-23): 237 chaining denies, 236 repeated in the same session. The deny now
shows the denied command split into atomic calls, and a rule denied again in the same session
says it is a fixed decision of the user before the rule's own text.
"""

import importlib.util
import json

from lume_tool.paths import REPO_ROOT

spec = importlib.util.spec_from_file_location("guardrail", REPO_ROOT / "scripts/guardrail.py")
guardrail = importlib.util.module_from_spec(spec)
spec.loader.exec_module(guardrail)
POLICY = guardrail.load_policy()


def reason(c):
    decision, why = guardrail.evaluate_shell_command(c, POLICY)
    assert decision == "deny", c
    return why


# since M-34 a chain of plain commands is judged part by part (test_guardrail_chain_parts.py); these
# lines have something that keeps them denied, and the reason still shows the calls to make


def test_and_chain_is_split_into_numbered_calls():
    why = reason("git add a.txt && git commit -m 'x y' &")
    assert "1) `git add a.txt`" in why and "2) `git commit -m 'x y'`" in why
    assert why.endswith("[regra: chaining]")


def test_cd_becomes_git_dash_c():
    why = reason("cd out/wt && git status -s &")
    assert "`git -C out/wt status -s`" in why and "sem o `cd`" in why


def test_or_and_background_are_explained():
    assert "anterior falhar" in reason("ls a || ls b &")
    assert "run_in_background" in reason("sleep 1 & ls")


def test_substitution_says_run_the_inner_command_first():
    why = reason("echo $(git rev-parse HEAD)")
    assert "dentro do `$(…)`" in why


def test_quoted_remote_script_is_not_split():
    # the quoted ssh script is one token: allowed as before, never split
    assert guardrail.evaluate_shell_command("ssh host 'a ; b'", POLICY)[0] != "deny"


def test_repeat_in_the_same_session_is_called_a_fixed_decision(tmp_path, monkeypatch):
    monkeypatch.setattr(guardrail, "WORKSPACE_ROOT", tmp_path)
    (tmp_path / ".ctx").mkdir()
    assert guardrail.repeat_count("s1", "chaining") == 1
    assert guardrail.repeat_preamble("chaining", 1) == ""
    assert guardrail.repeat_count("s1", "chaining") == 2
    assert "2ª vez" in guardrail.repeat_preamble("chaining", 2)
    # another session and another rule start over; no command is stored
    assert guardrail.repeat_count("s2", "chaining") == 1
    assert guardrail.repeat_count("s1", "file-tools:read") == 1
    data = json.loads((tmp_path / ".ctx/deny-sessions.json").read_text())
    assert set(data) == {"s1", "s2"} and "git" not in json.dumps(data)
    # no session id: not tracked
    assert guardrail.repeat_count("", "chaining") == 0
