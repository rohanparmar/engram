#!/usr/bin/env python3
"""Fail-closed, high-confidence secret scan for the tree and contribution diff."""

from __future__ import annotations

import argparse
from dataclasses import dataclass
import json
from pathlib import Path
import re
import subprocess
import sys


ROOT = Path(__file__).resolve().parents[1]
MAX_TEXT_BYTES = 5 * 1024 * 1024
MAX_HISTORY_ADDED_BYTES = 20 * 1024 * 1024
MAX_COMMIT_MESSAGE_BYTES = 1024 * 1024


@dataclass(frozen=True)
class Rule:
    identifier: str
    expression: re.Pattern[str]


RULES = (
    Rule("private-key-pem", re.compile(r"-----BEGIN (?:RSA |EC |OPENSSH )?PRIVATE KEY-----")),
    Rule("github-token", re.compile(r"\bgh[pousr]_[A-Za-z0-9]{36,255}\b")),
    Rule("github-fine-grained-pat", re.compile(r"\bgithub_pat_[A-Za-z0-9_]{82}\b")),
    Rule("npm-access-token", re.compile(r"\bnpm_[A-Za-z0-9]{36}\b")),
    Rule("gitlab-access-token", re.compile(r"\bglpat-[A-Za-z0-9_-]{20,255}\b")),
    Rule("aws-access-key", re.compile(r"\b(?:AKIA|ASIA)[A-Z0-9]{16}\b")),
    Rule("google-api-key", re.compile(r"\bAIza[0-9A-Za-z_-]{35}\b")),
    Rule("slack-token", re.compile(r"\bxox[baprs]-[0-9A-Za-z-]{20,255}\b")),
    Rule("stripe-live-secret", re.compile(r"\bsk_live_[0-9A-Za-z]{20,255}\b")),
    Rule("openai-secret", re.compile(r"\bsk-(?:proj-)?[A-Za-z0-9_-]{32,255}\b")),
    Rule(
        "assigned-high-entropy-secret",
        re.compile(
            r"(?i)\b(?:password|passwd|secret|access[_-]?token|api[_-]?key)\b"
            r"\s*[:=]\s*[\"']([A-Za-z0-9+/=_-]{32,255})[\"']"
        ),
    ),
)


def repository_paths(root: Path) -> list[Path]:
    completed = subprocess.run(
        ["git", "ls-files", "--cached", "--others", "--exclude-standard", "-z"],
        cwd=root,
        check=True,
        capture_output=True,
    )
    result: list[Path] = []
    for raw in completed.stdout.split(b"\0"):
        if not raw:
            continue
        relative = Path(raw.decode("utf-8", errors="strict"))
        candidate = (root / relative).resolve()
        if candidate.is_relative_to(root.resolve()) and candidate.is_file():
            result.append(candidate)
    return sorted(set(result))


def readable_text(path: Path) -> str | None:
    data = path.read_bytes()
    if len(data) > MAX_TEXT_BYTES:
        raise ValueError(f"tracked file exceeds {MAX_TEXT_BYTES} byte scan limit: {path}")
    if b"\0" in data:
        return None
    try:
        return data.decode("utf-8")
    except UnicodeDecodeError:
        return None


def scan_text(label: str, text: str) -> list[dict[str, object]]:
    findings: list[dict[str, object]] = []
    for rule in RULES:
        for match in rule.expression.finditer(text):
            line = text.count("\n", 0, match.start()) + 1
            findings.append(
                {
                    "rule": rule.identifier,
                    "location": label,
                    "line": line,
                    "redacted": True,
                }
            )
    return findings


def contribution_commits(root: Path, base_ref: str) -> list[str]:
    if not base_ref or base_ref.startswith("-"):
        raise ValueError("contribution base is empty or option-shaped")
    completed = subprocess.run(
        ["git", "rev-parse", "--verify", f"{base_ref}^{{commit}}"],
        cwd=root,
        check=False,
        capture_output=True,
        text=True,
    )
    if completed.returncode != 0:
        diagnostic = completed.stderr.strip() or completed.stdout.strip()
        raise ValueError(f"cannot resolve contribution base: {diagnostic}")
    base = completed.stdout.strip().lower()
    ancestor = subprocess.run(
        ["git", "merge-base", "--is-ancestor", base, "HEAD"],
        cwd=root,
        check=False,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    if ancestor.returncode != 0:
        raise ValueError(f"contribution base is not an ancestor of HEAD: {base}")
    completed = subprocess.run(
        ["git", "rev-list", "--reverse", "--topo-order", f"{base}..HEAD"],
        cwd=root,
        check=False,
        capture_output=True,
        text=True,
    )
    if completed.returncode != 0:
        diagnostic = completed.stderr.strip() or completed.stdout.strip()
        raise ValueError(f"cannot enumerate contribution commits: {diagnostic}")
    return [commit for commit in completed.stdout.splitlines() if commit]


def added_text_for_commit(root: Path, commit: str) -> str:
    parents = subprocess.run(
        ["git", "rev-list", "--parents", "-n", "1", commit],
        cwd=root,
        check=True,
        capture_output=True,
        text=True,
    ).stdout.split()
    if len(parents) < 2:
        raise ValueError(f"contribution commit has no parent boundary: {commit}")
    completed = subprocess.run(
        [
            "git",
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            "--unified=0",
            "--no-color",
            parents[1],
            commit,
            "--",
        ],
        cwd=root,
        check=False,
        capture_output=True,
    )
    if completed.returncode != 0:
        diagnostic = completed.stderr.decode("utf-8", errors="replace").strip()
        raise ValueError(f"cannot inspect contribution commit {commit}: {diagnostic}")

    additions: list[bytes] = []
    added_bytes = 0
    in_hunk = False
    for line in completed.stdout.splitlines():
        if line.startswith(b"diff --git "):
            in_hunk = False
        elif line.startswith(b"@@ "):
            in_hunk = True
        elif in_hunk and line.startswith(b"+"):
            addition = line[1:]
            added_bytes += len(addition) + 1
            if added_bytes > MAX_HISTORY_ADDED_BYTES:
                raise ValueError(
                    f"added text in contribution commit exceeds "
                    f"{MAX_HISTORY_ADDED_BYTES} bytes: {commit}"
                )
            additions.append(addition)
    return b"\n".join(additions).decode("utf-8", errors="replace")


def commit_message(root: Path, commit: str) -> str:
    completed = subprocess.run(
        ["git", "show", "--no-patch", "--format=%B", commit],
        cwd=root,
        check=False,
        capture_output=True,
    )
    if completed.returncode != 0:
        diagnostic = completed.stderr.decode("utf-8", errors="replace").strip()
        raise ValueError(f"cannot inspect contribution message {commit}: {diagnostic}")
    if len(completed.stdout) > MAX_COMMIT_MESSAGE_BYTES:
        raise ValueError(
            f"contribution commit message exceeds {MAX_COMMIT_MESSAGE_BYTES} bytes: {commit}"
        )
    return completed.stdout.decode("utf-8", errors="replace")


def scan(root: Path, requested: list[str], base_ref: str) -> list[dict[str, object]]:
    root = root.resolve()
    if requested:
        paths = []
        for raw in requested:
            candidate = (
                (root / raw).resolve() if not Path(raw).is_absolute() else Path(raw).resolve()
            )
            if not candidate.is_file():
                raise ValueError(f"secret-scan input is not a file: {raw}")
            paths.append(candidate)
    else:
        paths = repository_paths(root)

    findings: list[dict[str, object]] = []
    for path in paths:
        text = readable_text(path)
        if text is None:
            continue
        try:
            label = path.relative_to(root).as_posix()
        except ValueError:
            label = path.name
        findings.extend(scan_text(label, text))
    if not requested and base_ref:
        for commit in contribution_commits(root, base_ref):
            message = commit_message(root, commit)
            findings.extend(scan_text(f"contribution-message:{commit[:12]}", message))
            added_text = added_text_for_commit(root, commit)
            findings.extend(scan_text(f"contribution:{commit[:12]}", added_text))
    return findings


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--root", type=Path, default=ROOT)
    parser.add_argument("--base-ref", default="")
    parser.add_argument("--output", type=Path)
    parser.add_argument("paths", nargs="*")
    arguments = parser.parse_args()
    try:
        findings = scan(arguments.root, arguments.paths, arguments.base_ref)
    except (OSError, UnicodeError, subprocess.SubprocessError, ValueError) as error:
        print(f"Secret scan failed closed: {error}", file=sys.stderr)
        return 1

    report = {
        "schema_version": 1,
        "scanner": "engram-high-confidence-secret-policy",
        "finding_count": len(findings),
        "findings": findings,
    }
    if arguments.output:
        output = arguments.output
        if not output.is_absolute():
            output = arguments.root / output
        output.parent.mkdir(parents=True, exist_ok=True)
        output.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    if findings:
        for finding in findings:
            print(
                f"FAIL: {finding['location']}:{finding['line']}: "
                f"{finding['rule']} (value redacted)",
                file=sys.stderr,
            )
        return 1
    print("Secret policy scan passed with no high-confidence findings.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
