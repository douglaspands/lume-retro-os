"""scripts/guardrail.py and .agents/hooks.json: Antigravity hook contract and decisions."""

import importlib.util
import json
import os
import subprocess
import sys
from pathlib import Path

from lume_tool.paths import REPO_ROOT

spec = importlib.util.spec_from_file_location("guardrail", REPO_ROOT / "scripts/guardrail.py")
guardrail = importlib.util.module_from_spec(spec)
spec.loader.exec_module(guardrail)

HOOKS_PATH = REPO_ROOT / ".agents/hooks.json"
GUARDRAIL_SCRIPT = REPO_ROOT / "scripts/guardrail.py"
HOME = os.path.expanduser("~")


def run_hook(payload: dict) -> dict:
    env = {**os.environ, "CTX_EVENTS_LOG": "0"}
    proc = subprocess.run(
        [sys.executable, str(GUARDRAIL_SCRIPT)],
        input=json.dumps(payload),
        text=True,
        capture_output=True,
        check=True,
        cwd=str(REPO_ROOT / ".agents"),
        env=env,
    )
    return json.loads(proc.stdout)


def agy_payload(name: str, args: dict, *, cwd: str | None = None) -> dict:
    payload: dict = {
        "hookEventName": "PreToolUse",
        "workspacePaths": [str(REPO_ROOT)],
        "toolCall": {"name": name, "args": args},
    }
    if cwd is not None:
        payload["cwd"] = cwd
    return payload


def test_hooks_json_matches_antigravity_schema():
    data = json.loads(HOOKS_PATH.read_text(encoding="utf-8"))
    assert "ctx-guardrail" in data
    pre = data["ctx-guardrail"]["PreToolUse"]
    assert isinstance(pre, list) and len(pre) == 1
    assert pre[0]["matcher"] == "*"
    hooks = pre[0]["hooks"]
    assert isinstance(hooks, list) and len(hooks) == 1
    entry = hooks[0]
    assert entry["type"] == "command"
    assert entry["command"] == "../scripts/venv-python ../scripts/guardrail.py"
    assert entry["timeout"] == 10
    # Relative paths resolve from .agents/
    parts = entry["command"].split()
    for part in parts:
        resolved = (HOOKS_PATH.parent / part).resolve()
        assert resolved.is_file(), f"Missing hook binary/script: {resolved}"


def test_detect_harness_recognizes_antigravity_and_keeps_others():
    assert guardrail.detect_harness(agy_payload("run_command", {"CommandLine": "ls"})) == "antigravity"
    assert guardrail.detect_harness({"hookEventName": "PreToolUse"}) == "antigravity"
    assert guardrail.detect_harness({"hook_event_name": "PreToolUse", "tool_name": "Bash"}) == "claude"
    assert guardrail.detect_harness({"hook_event_name": "PreToolUse", "turn_id": "1"}) == "codex"
    assert guardrail.detect_harness({"hook_event_name": "BeforeTool"}) == "gemini"
    assert guardrail.detect_harness({"hook_event_name": "beforeShellExecution"}) == "cursor"


def test_extract_request_reads_tool_call():
    kind, value, name = guardrail.extract_request(
        agy_payload("run_command", {"CommandLine": "git status -s -b"}), "antigravity"
    )
    assert (kind, value, name) == ("shell", "git status -s -b", "run_command")

    kind, value, name = guardrail.extract_request(
        agy_payload("read_file", {"Path": str(REPO_ROOT / "README.md")}), "antigravity"
    )
    assert (kind, value, name) == ("file", str(REPO_ROOT / "README.md"), "read_file")

    kind, value, name = guardrail.extract_request(
        agy_payload("ask_question", {"questions": []}), "antigravity"
    )
    assert (kind, value, name) == ("other", "", "ask_question")


def test_format_response_maps_defer_to_ask_and_ask_to_force_ask():
    assert guardrail.format_response("antigravity", "allow", "ok")["decision"] == "allow"
    assert guardrail.format_response("antigravity", "defer", "out")["decision"] == "ask"
    assert guardrail.format_response("antigravity", "ask", "strong")["decision"] == "force_ask"
    assert guardrail.format_response("antigravity", "deny", "blocked")["decision"] == "deny"


def test_end_to_end_decisions_for_antigravity():
    # Allowed commands
    assert run_hook(agy_payload("run_command", {"CommandLine": "git status -s -b"}))["decision"] == "allow"
    assert run_hook(agy_payload("run_command", {"CommandLine": ".venv/bin/ctx status"}))["decision"] == "allow"

    # Out-of-whitelist (defer -> ask)
    assert run_hook(agy_payload("run_command", {"CommandLine": "date"}))["decision"] == "ask"

    # Strong ask (-> force_ask; refused while the away mode of this PC is on)
    strong = "deny" if guardrail.user_is_away(guardrail.load_policy()) else "force_ask"
    assert run_hook(agy_payload("run_command", {"CommandLine": "git push"}))["decision"] == strong
    assert run_hook(agy_payload("run_command", {"CommandLine": "sudo ls"}))["decision"] == strong
    assert run_hook(agy_payload("edit_file", {"Path": str(REPO_ROOT / "policy.toml")}))["decision"] == strong

    # Deny (destructive, chaining, forbidden toolchain, secret path)
    assert run_hook(agy_payload("run_command", {"CommandLine": "rm -rf /"}))["decision"] == "deny"
    assert run_hook(agy_payload("run_command", {"CommandLine": "git status & ls"}))["decision"] == "deny"
    # a chain is judged part by part (M-34)
    assert run_hook(agy_payload("run_command", {"CommandLine": "git status && ls"}))["decision"] == "allow"
    assert run_hook(agy_payload("run_command", {"CommandLine": "git status && git push"}))["decision"] == strong
    assert run_hook(agy_payload("run_command", {"CommandLine": "python3 script.py"}))["decision"] == "deny"
    assert run_hook(agy_payload("read_file", {"Path": f"{HOME}/.ssh/id_rsa"}))["decision"] == "deny"

    # Workspace relative path resolved via workspacePaths[0] when cwd is omitted
    assert run_hook(agy_payload("read_file", {"Path": "README.md"}))["decision"] == "allow"
    assert run_hook(agy_payload("edit_file", {"Path": "README.md"}))["decision"] == "allow"

    # Brain artifacts allow read and write
    brain_file = f"{HOME}/.gemini/antigravity-cli/brain/test-conv/plan.md"
    assert run_hook(agy_payload("write_file", {"Path": brain_file}))["decision"] == "allow"
    assert run_hook(agy_payload("read_file", {"Path": brain_file}))["decision"] == "allow"


def test_file_tools_coaching_cites_antigravity_tools():
    # the mode is given here: the project's own policy.toml has it "off" (MELHORIAS.md M-23)
    coach = {"file_tools": {"mode": "coach", "harnesses": ["antigravity"]}}
    decision, reason = guardrail.file_tools_decision("cat README.md", coach, "antigravity")
    assert decision == "deny"
    assert "read_file" in reason

    decision, reason = guardrail.file_tools_decision("sed -i 's/a/b/' README.md", coach, "antigravity")
    assert decision == "deny"
    assert "edit_file" in reason
    assert "write_file" in reason

    off = {"file_tools": {"mode": "off", "harnesses": ["antigravity"]}}
    assert guardrail.file_tools_decision("cat README.md", off, "antigravity") is None
