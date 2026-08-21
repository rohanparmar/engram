"""Canonical Dockerfile instruction normalization and receipt hashing."""

from __future__ import annotations

import hashlib
import json


def dockerfile_instructions(source: str) -> list[tuple[str, str]]:
    """Return logical Dockerfile instructions, excluding comment-only lines."""

    instructions: list[tuple[str, str]] = []
    pending = ""
    for raw in source.splitlines():
        stripped = raw.lstrip()
        if not pending and (not stripped or stripped.startswith("#")):
            continue
        continued = raw.rstrip().endswith("\\")
        piece = raw.rstrip()
        if continued:
            piece = piece[:-1]
        pending = f"{pending} {piece.strip()}".strip()
        if continued:
            continue
        keyword, separator, value = pending.partition(" ")
        instructions.append((keyword.upper(), value.strip() if separator else ""))
        pending = ""
    if pending:
        keyword, separator, value = pending.partition(" ")
        instructions.append((keyword.upper(), value.strip() if separator else ""))
    return instructions


def dockerfile_instructions_sha256(source: str) -> str:
    """Hash the canonical normalized instruction stream."""

    payload = json.dumps(dockerfile_instructions(source), separators=(",", ":")).encode("utf-8")
    return hashlib.sha256(payload).hexdigest()


def dockerfile_instruction_failures(source: str, expected_sha256: object) -> list[str]:
    """Return a controlled mismatch for a malformed or drifted receipt."""

    actual = dockerfile_instructions_sha256(source)
    if actual == expected_sha256:
        return []
    return [
        "Dockerfile normalized instruction stream differs from the exact receipt "
        f"(expected={expected_sha256!r}, actual={actual})"
    ]
