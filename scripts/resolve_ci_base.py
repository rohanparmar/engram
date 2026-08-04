#!/usr/bin/env python3
"""Resolve one immutable, candidate-ancestor base commit for CI comparisons."""

from __future__ import annotations

import argparse
import re
import subprocess
import sys


SHA = re.compile(r"^[0-9a-fA-F]{40}$")


class BaseResolutionError(RuntimeError):
    """An event field cannot establish a safe comparison boundary."""


def git(*arguments: str, check: bool = True) -> str:
    completed = subprocess.run(
        ["git", *arguments],
        check=False,
        capture_output=True,
        text=True,
    )
    if check and completed.returncode != 0:
        diagnostic = completed.stderr.strip() or completed.stdout.strip()
        raise BaseResolutionError(
            f"git {' '.join(arguments)} failed" + (f": {diagnostic}" if diagnostic else "")
        )
    return completed.stdout.strip()


def commit(value: str, label: str) -> str:
    if not SHA.fullmatch(value):
        raise BaseResolutionError(f"{label} must be a full 40-hex commit SHA")
    normalized = value.lower()
    git("cat-file", "-e", f"{normalized}^{{commit}}")
    return normalized


def is_ancestor(base: str, candidate: str) -> bool:
    completed = subprocess.run(
        ["git", "merge-base", "--is-ancestor", base, candidate],
        check=False,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    return completed.returncode == 0


def resolve(arguments: argparse.Namespace) -> str:
    candidate = commit(arguments.candidate_sha, "candidate SHA")
    event = arguments.event_name

    if event == "pull_request":
        base = commit(arguments.pull_request_base_sha, "pull request base SHA")
    elif event == "merge_group":
        base = commit(arguments.merge_group_base_sha, "merge-group base SHA")
    elif event == "push":
        before = arguments.push_before_sha
        if before == "0" * 40:
            parents = git("rev-list", "--parents", "-n", "1", candidate).split()
            kind = "initial" if len(parents) == 1 else "non-initial"
            raise BaseResolutionError(
                f"zero push boundary is unsupported for a {kind} push; "
                "an explicit commit boundary is required"
            )
        base = commit(before, "push before SHA")
        if base == candidate:
            raise BaseResolutionError("push before SHA must differ from candidate SHA")
    else:
        raise BaseResolutionError(f"unsupported CI event: {event or '<empty>'}")

    if not is_ancestor(base, candidate):
        raise BaseResolutionError(
            f"resolved base {base} is not an ancestor of candidate {candidate}"
        )
    return base


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--event-name", required=True)
    parser.add_argument("--candidate-sha", required=True)
    parser.add_argument("--pull-request-base-sha", default="")
    parser.add_argument("--merge-group-base-sha", default="")
    parser.add_argument("--push-before-sha", default="")
    parser.add_argument("--default-branch", default="main")
    arguments = parser.parse_args()
    try:
        print(resolve(arguments))
    except BaseResolutionError as error:
        print(f"CI base resolution failed: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
