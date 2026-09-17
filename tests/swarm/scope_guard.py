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
CATALOG = "specs/homewalk-demo/v1/manifest.json"
CATALOG_REFRESH = "docs/campaigns/swarm-demo/evidence/shared-catalog-image-teaching-order.json"
CATALOG_REFRESH_SHA256 = "1a84cb219f05c528c85638477a09755db36d50082f83fa3ad10123edf441d2d7"
# Exact approved foundation corrections, also checked by the pinned catalog
# transition. The original protection manifest and historical receipts stay intact.
RECONCILED_FILES = {
    "services/hub/tests/homewalk/current_consent_original_fixture.rs": "0fe702b3135fc670bfd7c369e892b73707635fe5f04b4c2ffd74fcaa328305d7",
    "services/hub/src/homewalk/app_source_material.rs": "821e60211de245f3514173fc1ca9d436991d0777e74f227c14bea961885f598b",
}
# Exact reviewed canonical migration-0042 login SQL. Its historical table/lock
# names are foundation reuse, not an import or call into the external runtime.
# Any byte change requires a new review; other matches remain forbidden.
FOUNDATION_LOGIN_SQL = "services/hub/src/mission/local_database.rs"
FOUNDATION_LOGIN_SQL_SHA256 = "0e2389651eca8d8305ce3652ad22c7fdfd91e9200d3db86becfd1e5efa42792b"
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


def refreshed_catalog_digest(original_digest: str) -> str:
    """One pinned derived-metadata transition; never exempt the legacy catalog."""
    receipt_path = ROOT / CATALOG_REFRESH
    check_regular(receipt_path)
    raw = receipt_path.read_bytes()
    if hashlib.sha256(raw).hexdigest() != CATALOG_REFRESH_SHA256:
        raise ValueError("CATALOG_REFRESH_CHANGED")
    receipt = json.loads(raw)
    original = ROOT / receipt["original_path"]
    check_regular(original)
    before = original.read_bytes()
    if (
        hashlib.sha256(before).hexdigest() != original_digest
        or receipt["before_sha256"] != original_digest
    ):
        raise ValueError("ORIGINAL_CATALOG_CHANGED")
    current = ROOT / CATALOG
    check_regular(current)
    after = current.read_bytes()
    if (
        receipt["catalog_path"] != CATALOG
        or hashlib.sha256(after).hexdigest() != receipt["after_sha256"]
    ):
        raise ValueError("PROTECTED_PATH_CHANGED: " + CATALOG)
    left, right = json.loads(before), json.loads(after)
    previous = {entry["path"]: entry["sha256"] for entry in left.pop("files")}
    following = {entry["path"]: entry["sha256"] for entry in right.pop("files")}
    changes = [
        {"path": path, "before_sha256": previous[path], "after_sha256": following[path]}
        for path in sorted(previous.keys() & following.keys())
        if previous[path] != following[path]
    ]
    if left != right or previous.keys() != following.keys() or changes != receipt["changes"]:
        raise ValueError("CATALOG_TRANSITION_INVALID")
    for change in changes:
        path = ROOT / change["path"]
        check_regular(path)
        if hashlib.sha256(path.read_bytes()).hexdigest() != change["after_sha256"]:
            raise ValueError("SHARED_PATH_CHANGED: " + change["path"])
    return receipt["after_sha256"]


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
        expected = (
            refreshed_catalog_digest(entry["sha256"])
            if entry["path"] == CATALOG
            else RECONCILED_FILES.get(entry["path"], entry["sha256"])
        )
        if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != expected:
            raise ValueError(f"PROTECTED_PATH_CHANGED: {entry['path']}")
    for name in RUNTIME_PATHS:
        path = ROOT / name
        check_regular(path)
        if not path.exists():
            continue
        for source in runtime_files(path):
            check_regular(source)
            if source.is_file():
                content = source.read_bytes()
                if b"homewalk" in content.lower() and not (
                    source.relative_to(ROOT).as_posix() == FOUNDATION_LOGIN_SQL
                    and hashlib.sha256(content).hexdigest() == FOUNDATION_LOGIN_SQL_SHA256
                ):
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
