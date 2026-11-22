#!/usr/bin/env python3
"""Audit executed or proposed shell commands against policy.toml and scripts/guardrail.py.

Shared helper for the `command-audit` skill (Claude Code and Antigravity).
Extracts shell commands from AGY/Claude transcripts (or explicit --cmd arguments),
evaluates each with the repository's real guardrail, and simulates adding a tight
prefix to [commands].allow to check whether promotion would actually take effect.
"""
from __future__ import annotations

import argparse
import copy
import importlib.util
import json
import shlex
import sys
import time
from collections import defaultdict
from pathlib import Path
from typing import Any

# Commands whose subcommands have very different risk profiles: keep 2-3 tokens as prefix.
MULTI_TOKEN_BINS = {
    "git",
    "cargo",
    "openspec",
    "podman",
    "docker",
    "systemctl",
    "dnf",
    "uv",
    "ctx",
    ".venv/bin/ctx",
    ".venv/bin/lume",
    "lume",
    "ip",
    "asdf",
}

SUBCOMMAND_PAIR_BINS = {
    (".venv/bin/lume", "dev"),
    ("lume", "dev"),
    ("git", "worktree"),
    ("openspec", "instructions"),
    ("openspec", "store"),
    (".venv/bin/ctx", "rule"),
    (".venv/bin/ctx", "fact"),
    (".venv/bin/ctx", "recipe"),
    (".venv/bin/ctx", "upstream"),
    ("ctx", "rule"),
    ("ctx", "fact"),
    ("ctx", "recipe"),
    ("ctx", "upstream"),
}

NEVER_PROMOTE_BINS = {
    "ssh",
    "scp",
    "sftp",
    "sudo",
    "su",
    "doas",
    "rm",
    "dd",
    "mkfs",
    "fdisk",
    "parted",
    "mount",
    "umount",
    "chmod",
    "chown",
    "kill",
    "pkill",
    "killall",
    "reboot",
    "poweroff",
    "shutdown",
}

CAUTION_PREFIXES = {
    ".venv/bin/lume build",
    ".venv/bin/lume push",
    ".venv/bin/lume flash",
    ".venv/bin/lume pkg",
    "lume build",
    "lume push",
    "lume flash",
    "lume pkg",
    "git worktree add",
    "git worktree remove",
    "git branch -D",
    "git branch -d",
    "podman run",
    "podman build",
    "docker run",
    "docker build",
}

SAFE_READ_SUBCOMMANDS = {
    ("git", "status"),
    ("git", "diff"),
    ("git", "log"),
    ("git", "show"),
    ("git", "branch"),
    ("git", "worktree", "list"),
    ("cargo", "test"),
    ("cargo", "check"),
    ("openspec", "list"),
    ("openspec", "status"),
    ("openspec", "show"),
    ("openspec", "validate"),
    ("openspec", "instructions", "apply"),
    ("openspec", "instructions", "propose"),
    ("openspec", "store", "list"),
    (".venv/bin/pytest",),
    (".venv/bin/lume", "build", "--help"),
    (".venv/bin/lume", "push", "--help"),
}


def find_repo_root(start: Path) -> Path:
    for cur in (start, *start.parents):
        if (cur / "policy.toml").is_file() and (cur / "scripts" / "guardrail.py").is_file():
            return cur
    raise SystemExit("error: could not locate policy.toml and scripts/guardrail.py")


def load_guardrail(repo_root: Path):
    spec = importlib.util.spec_from_file_location(
        "repo_guardrail", repo_root / "scripts" / "guardrail.py"
    )
    if spec is None or spec.loader is None:
        raise SystemExit("error: failed to load scripts/guardrail.py")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def suggest_prefix(cmd: str) -> str:
    stripped = cmd.strip()
    if not stripped:
        return ""
    try:
        tokens = shlex.split(stripped)
    except ValueError:
        tokens = stripped.split()
    if not tokens:
        return ""

    # Strip leading KEY=VALUE env assignments for prefix suggestion only.
    idx = 0
    while idx < len(tokens) and "=" in tokens[idx] and not tokens[idx].startswith("-"):
        idx += 1
    if idx >= len(tokens):
        return tokens[0]
    tokens = tokens[idx:]

    head = tokens[0]
    if len(tokens) >= 3 and (tokens[0], tokens[1]) in SUBCOMMAND_PAIR_BINS:
        if not tokens[2].startswith("-"):
            return " ".join(tokens[:3])
    if len(tokens) >= 2 and tokens[0] in MULTI_TOKEN_BINS:
        if not tokens[1].startswith("-"):
            return " ".join(tokens[:2])
    return head


def _unwrap_cmd(raw: str) -> str:
    s = raw.strip()
    if len(s) >= 2 and s[0] == '"' and s[-1] == '"':
        try:
            unwrapped = json.loads(s)
            if isinstance(unwrapped, str):
                return unwrapped.strip()
        except json.JSONDecodeError:
            pass
    return s


def extract_from_transcript(path: Path) -> list[str]:
    commands: list[str] = []
    try:
        text = path.read_text(encoding="utf-8", errors="replace")
    except OSError:
        return commands

    for line in text.splitlines():
        line = line.strip()
        if not line:
            continue
        try:
            obj = json.loads(line)
        except json.JSONDecodeError:
            continue
        _walk_json_for_commands(obj, commands)
    return commands


def _walk_json_for_commands(obj: Any, out: list[str]) -> None:
    if isinstance(obj, dict):
        # Antigravity transcript format: tool call args with CommandLine
        if "CommandLine" in obj and isinstance(obj["CommandLine"], str):
            cmd = _unwrap_cmd(obj["CommandLine"])
            if cmd:
                out.append(cmd)
        # Claude Code transcript format: tool_use name=="Bash" with input.command
        if obj.get("name") == "Bash" and isinstance(obj.get("input"), dict):
            raw = obj["input"].get("command")
            if isinstance(raw, str):
                cmd = _unwrap_cmd(raw)
                if cmd:
                    out.append(cmd)
        for v in obj.values():
            if isinstance(v, (dict, list)):
                _walk_json_for_commands(v, out)
    elif isinstance(obj, list):
        for item in obj:
            if isinstance(item, (dict, list)):
                _walk_json_for_commands(item, out)


def discover_transcripts(repo_root: Path, days: int) -> list[Path]:
    cutoff = time.time() - days * 86400
    found: list[Path] = []
    repo_str = str(repo_root)

    agy_root = Path.home() / ".gemini" / "antigravity-cli" / "brain"
    if agy_root.is_dir():
        for p in agy_root.glob("*/.system_generated/logs/transcript.jsonl"):
            try:
                if p.stat().st_mtime >= cutoff:
                    head = p.read_text(encoding="utf-8", errors="replace")[:8192]
                    if repo_str in head or repo_root.name in head:
                        found.append(p)
            except OSError:
                continue

    claude_root = Path.home() / ".claude" / "projects"
    if claude_root.is_dir():
        slug = repo_str.replace("/", "-")
        for proj in claude_root.iterdir():
            if not proj.is_dir():
                continue
            if proj.name == slug or repo_root.name in proj.name:
                for p in proj.glob("*.jsonl"):
                    try:
                        if p.stat().st_mtime >= cutoff:
                            found.append(p)
                    except OSError:
                        continue

    return sorted(found, key=lambda p: p.stat().st_mtime, reverse=True)


def classify_recommendation(
    prefix: str,
    decision: str,
    sim_decision: str,
    policy: dict[str, Any],
) -> tuple[str, str]:
    if decision == "allow":
        return "already-allow", "Already allowed by policy.toml"
    if decision == "deny":
        return "never", "Blocked by guardrail (security, chaining, toolchain, or coaching)"

    tokens = prefix.split()
    head = tokens[0] if tokens else ""
    base = Path(head).name
    wrappers = set(policy.get("commands", {}).get("wrappers", []))

    if base in wrappers or head in wrappers:
        return "never", "Opaque wrapper; never add to allow"
    if base in NEVER_PROMOTE_BINS or head in NEVER_PROMOTE_BINS:
        return "keep-ask", "Remote/destructive/privileged binary; keep ask"
    if prefix in CAUTION_PREFIXES:
        return "caution-or-recipe", "Side effects (build/push/worktree/container); evaluate carefully or use a recipe"
    if decision == "ask":
        return "keep-ask", "Matches [commands].ask or sensitive operation"
    if sim_decision != "allow":
        return "blocked-by-other-rule", f"Adding prefix to allow still yields '{sim_decision}'"
    if tuple(tokens) in SAFE_READ_SUBCOMMANDS:
        return "candidate", "Read-only / workspace test command; safe allow candidate"
    return "review", "Defer command; review flags/side effects before adding to [commands].allow"


def read_recent_denials(repo_root: Path, days: int) -> dict[str, int]:
    path = repo_root / ".ctx" / "events.jsonl"
    if not path.is_file():
        return {}
    cutoff = time.time() - days * 86400
    counts: dict[str, int] = defaultdict(int)
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        try:
            ev = json.loads(line)
        except json.JSONDecodeError:
            continue
        if ev.get("cmd") == "guardrail" and ev.get("decision") == "deny":
            if float(ev.get("ts", 0)) >= cutoff:
                counts[str(ev.get("rule", "?"))] += 1
    return dict(sorted(counts.items(), key=lambda kv: (-kv[1], kv[0])))


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Validate shell commands against policy.toml and scripts/guardrail.py."
    )
    parser.add_argument("--cmd", action="append", default=[], help="Explicit command to validate (repeatable)")
    parser.add_argument("--transcript", action="append", default=[], help="Transcript JSONL file to scan (repeatable)")
    parser.add_argument("--days", type=int, default=7, help="Days back when auto-discovering transcripts (default: 7)")
    parser.add_argument("--json", action="store_true", dest="as_json", help="Emit JSON output")
    parser.add_argument("--all", action="store_true", dest="show_all", help="Include commands already in allow")
    args = parser.parse_args()

    repo_root = find_repo_root(Path.cwd())
    guardrail = load_guardrail(repo_root)
    policy = guardrail.load_policy()

    commands: list[str] = list(args.cmd)
    transcripts: list[Path] = [Path(p).expanduser() for p in args.transcript]
    if not commands and not transcripts:
        transcripts = discover_transcripts(repo_root, args.days)
    for t in transcripts:
        commands.extend(extract_from_transcript(t))

    groups: dict[tuple[str, str], dict[str, Any]] = {}
    totals: dict[str, int] = defaultdict(int)

    for cmd in commands:
        decision, reason = guardrail.evaluate_shell_command(cmd, policy)
        totals[decision] += 1
        prefix = suggest_prefix(cmd)
        key = (prefix, decision)
        if key not in groups:
            # Simulate adding this prefix to [commands].allow
            sim_policy = copy.deepcopy(policy)
            allow_list = sim_policy.setdefault("commands", {}).setdefault("allow", [])
            if prefix and prefix not in allow_list:
                allow_list.append(prefix)
            sim_decision, _ = guardrail.evaluate_shell_command(cmd, sim_policy)
            rec, note = classify_recommendation(prefix, decision, sim_decision, policy)
            groups[key] = {
                "prefix": prefix,
                "decision": decision,
                "sim_decision": sim_decision,
                "recommendation": rec,
                "note": note,
                "reason": reason,
                "count": 0,
                "example": cmd[:140],
            }
        groups[key]["count"] += 1

    rows = sorted(groups.values(), key=lambda r: (r["decision"] == "allow", -r["count"], r["prefix"]))
    if not args.show_all:
        rows = [r for r in rows if r["decision"] != "allow"]

    denials = read_recent_denials(repo_root, args.days) if not args.cmd else {}

    if args.as_json:
        print(
            json.dumps(
                {
                    "repo_root": str(repo_root),
                    "transcripts_scanned": len(transcripts),
                    "total_commands": len(commands),
                    "by_decision": dict(totals),
                    "recent_denial_rules": denials,
                    "entries": rows,
                },
                indent=2,
                ensure_ascii=False,
            )
        )
        return 0

    print(
        f"Audited {len(commands)} commands from {len(transcripts)} transcript(s) "
        f"(allow={totals['allow']}, defer={totals['defer']}, ask={totals['ask']}, deny={totals['deny']})."
    )
    if not rows:
        print("No non-allow commands found.")
    else:
        print("\n| Prefix | Count | Current | If added | Verdict | Note |")
        print("|---|---:|---|---|---|---|")
        for r in rows:
            print(
                f"| `{r['prefix']}` | {r['count']} | `{r['decision']}` | `{r['sim_decision']}` "
                f"| `{r['recommendation']}` | {r['note']} |"
            )

    if denials:
        print("\nRecent guardrail denials in .ctx/events.jsonl:")
        for rule, cnt in denials.items():
            print(f"  - {rule}: {cnt}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
