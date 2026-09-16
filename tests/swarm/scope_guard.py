#!/usr/bin/env python3
"""Check the bounded campaign without accessing any external checkout."""

from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import sys


ROOT = Path(__file__).resolve().parents[2]
PROTECTION = "docs/campaigns/swarm-demo/protected-paths.json"
PROTECTION_SHA256 = "0b85de7dc9ff49904915954274be1053c9e1e4ea7ad3c1fbf30a6c9777a1f246"
RUNTIME_PATHS = (
    "tools/swarm",
    "python/engram_swarm",
    "sdk/python/swarm-demo",
    "ui/swarm",
    "demo/swarm",
    "crates/engram-mission",
    "services/hub/src/mission",
    "services/inspector-api/src/swarm",
    "crates/engram-execution/src/swarm.rs",
)


def check_regular(path: Path) -> None:
    if any(part.is_symlink() for part in (path, *path.parents) if part.is_relative_to(ROOT)):
        raise ValueError(f"FORBIDDEN_SYMLINK: {path.relative_to(ROOT)}")


def runtime_files(path: Path):
    if path.is_file():
        yield path
        return
    for directory, subdirectories, files in os.walk(path, followlinks=False):
        current = Path(directory)
        for name in list(subdirectories):
            child = current / name
            check_regular(child)
            # pnpm owns these installed links; the source and lockfile stay in
            # scope. The install root itself must still be a real directory.
            if child == ROOT / "ui/swarm/node_modules":
                subdirectories.remove(name)
        for name in files:
            yield current / name


def check_scope() -> int:
    receipt = ROOT / PROTECTION
    check_regular(receipt)
    wire = receipt.read_bytes()
    if hashlib.sha256(wire).hexdigest() != PROTECTION_SHA256:
        raise ValueError("PROTECTION_MANIFEST_CHANGED")
    entries = json.loads(wire)["files"]
    for entry in entries:
        path = ROOT / entry["path"]
        check_regular(path)
        if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != entry["sha256"]:
            raise ValueError(f"PROTECTED_PATH_CHANGED: {entry['path']}")
    for name in RUNTIME_PATHS:
        path = ROOT / name
        check_regular(path)
        if not path.exists():
            continue
        for source in runtime_files(path):
            check_regular(source)
            if source.is_file() and b"homewalk" in source.read_bytes().lower():
                raise ValueError(f"FORBIDDEN_DEPENDENCY: {source.relative_to(ROOT)}")
    in_swarm_recipe = False
    for line in (ROOT / "justfile").read_text().splitlines():
        if line and not line[0].isspace() and not line.startswith("#"):
            in_swarm_recipe = line.startswith("swarm-")
        if in_swarm_recipe and "homewalk" in line.lower():
            raise ValueError("FORBIDDEN_DEPENDENCY: justfile swarm recipe")
    print(f"SWARM_SCOPE_PASS: {len(entries)} protected files; no external checkout accessed")
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(check_scope())
    except (OSError, ValueError) as error:
        print(f"SWARM_SCOPE_FAILED: {error}", file=sys.stderr)
        raise SystemExit(1) from error
