#!/usr/bin/env python3
"""Check every Git-visible source plus changed repository data/config files."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys


ROOT = Path(__file__).resolve().parents[1]
EXCLUDED_PREFIXES = ("gen/", ".cache/", ".venv/", "node_modules/")
COMMIT_SHA = re.compile(r"^[0-9a-fA-F]{40}$")
PRETTIER_EXCLUDED_PATHS = frozenset(
    {
        # This canonical, hand-maintained graph predates the repository's
        # Prettier policy. Formatting one status edit would rewrite the whole
        # file and destroy review locality, so its exact path remains exempt.
        "Engram_Agent_Task_Graph_v1.0.yaml",
        "pnpm-lock.yaml",
        "tests/conformance/cpp/dependencies.lock.json",
        # Exact authored scene and native qualification bytes are hash-linked
        # in their package/evidence manifests; regenerate or requalify them.
        "demo/swarm/assets/authored-worksite-v1/scene-package.json",
        "demo/swarm/assets/authored-worksite-v1/light-probes.json",
        "demo/swarm/assets/authored-worksite-v1/navigation.json",
        "demo/swarm/assets/construction-worksite-v1/scene-package.json",
        "demo/swarm/assets/construction-worksite-v1/native-visuals.json",
        "demo/swarm/assets/construction-worksite-v1/light-probes.json",
        "demo/swarm/assets/construction-worksite-v1/navigation.json",
        "demo/swarm/assets/construction-full-worksite-v3/scene-package.json",
        "demo/swarm/assets/construction-full-worksite-v3/native-visuals.json",
        "demo/swarm/assets/construction-full-worksite-v3/native-fixed-visuals.json",
        "demo/swarm/assets/construction-full-worksite-v3/light-probes.json",
        "demo/swarm/assets/construction-full-worksite-v3/navigation.json",
        "demo/swarm/assets/construction-full-worksite-v4/scene-package.json",
        "demo/swarm/assets/construction-full-worksite-v4/native-visuals.json",
        "demo/swarm/assets/construction-full-worksite-v4/native-fixed-visuals.json",
        "demo/swarm/assets/construction-full-worksite-v4/light-probes.json",
        "demo/swarm/assets/construction-full-worksite-v4/navigation.json",
        "demo/swarm/assets/construction-full-worksite-v5/scene-package.json",
        "demo/swarm/assets/construction-full-worksite-v5/native-visuals.json",
        "demo/swarm/assets/construction-full-worksite-v5/native-fixed-visuals.json",
        "demo/swarm/assets/construction-full-worksite-v5/light-probes.json",
        "demo/swarm/assets/construction-full-worksite-v5/navigation.json",
        "demo/swarm/physics/g1-profile.json",
        "demo/swarm/assets/construction-full-worksite-v6/scene-package.json",
        "demo/swarm/assets/construction-full-worksite-v6/native-visuals.json",
        "demo/swarm/assets/construction-full-worksite-v6/native-fixed-visuals.json",
        "demo/swarm/assets/construction-full-worksite-v6/light-probes.json",
        "demo/swarm/assets/construction-full-worksite-v6/navigation.json",
        "demo/swarm/physics/construction-full-v6/battery.json",
        "demo/swarm/physics/construction-full-v6/charging.json",
        "demo/swarm/physics/construction-full-v6/energy.json",
        "demo/swarm/physics/construction-full-v6/manifest.json",
        "demo/swarm/physics/construction-full-v6/profile.json",
        "demo/swarm/physics/construction-full-v6/routes.json",
        "demo/swarm/physics/construction-full-v6/stock.json",
        "demo/swarm/assets/construction-full-worksite-v7/scene-package.json",
        "demo/swarm/assets/construction-full-worksite-v7/native-visuals.json",
        "demo/swarm/assets/construction-full-worksite-v7/native-fixed-visuals.json",
        "demo/swarm/assets/construction-full-worksite-v7/light-probes.json",
        "demo/swarm/assets/construction-full-worksite-v7/navigation.json",
        "demo/swarm/physics/construction-full-v7/battery.json",
        "demo/swarm/physics/construction-full-v7/charging.json",
        "demo/swarm/physics/construction-full-v7/energy.json",
        "demo/swarm/physics/construction-full-v7/manifest.json",
        "demo/swarm/physics/construction-full-v7/profile.json",
        "demo/swarm/physics/construction-full-v7/routes.json",
        "demo/swarm/physics/construction-full-v7/stock.json",
        "demo/swarm/assets/construction-full-worksite-v8/scene-package.json",
        "demo/swarm/assets/construction-full-worksite-v8/native-visuals.json",
        "demo/swarm/assets/construction-full-worksite-v8/native-fixed-visuals.json",
        "demo/swarm/assets/construction-full-worksite-v8/light-probes.json",
        "demo/swarm/assets/construction-full-worksite-v8/navigation.json",
        "demo/swarm/physics/construction-full-v8/battery.json",
        "demo/swarm/physics/construction-full-v8/charging.json",
        "demo/swarm/physics/construction-full-v8/energy.json",
        "demo/swarm/physics/construction-full-v8/manifest.json",
        "demo/swarm/physics/construction-full-v8/profile.json",
        "demo/swarm/physics/construction-full-v8/routes.json",
        "demo/swarm/physics/construction-full-v8/stock.json",
        "demo/swarm/assets/construction-full-worksite-v9/scene-package.json",
        "demo/swarm/assets/construction-full-worksite-v9/native-visuals.json",
        "demo/swarm/assets/construction-full-worksite-v9/native-fixed-visuals.json",
        "demo/swarm/assets/construction-full-worksite-v9/light-probes.json",
        "demo/swarm/assets/construction-full-worksite-v9/navigation.json",
        "demo/swarm/physics/construction-full-v9/battery.json",
        "demo/swarm/physics/construction-full-v9/charging.json",
        "demo/swarm/physics/construction-full-v9/energy.json",
        "demo/swarm/physics/construction-full-v9/manifest.json",
        "demo/swarm/physics/construction-full-v9/profile.json",
        "demo/swarm/physics/construction-full-v9/routes.json",
        "demo/swarm/physics/construction-full-v9/stock.json",
        "demo/swarm/assets/construction-full-worksite-v10/scene-package.json",
        "demo/swarm/assets/construction-full-worksite-v10/native-visuals.json",
        "demo/swarm/assets/construction-full-worksite-v10/native-fixed-visuals.json",
        "demo/swarm/assets/construction-full-worksite-v10/light-probes.json",
        "demo/swarm/assets/construction-full-worksite-v10/navigation.json",
        "demo/swarm/physics/construction-full-v10/battery.json",
        "demo/swarm/physics/construction-full-v10/charging.json",
        "demo/swarm/physics/construction-full-v10/energy.json",
        "demo/swarm/physics/construction-full-v10/manifest.json",
        "demo/swarm/physics/construction-full-v10/profile.json",
        "demo/swarm/physics/construction-full-v10/routes.json",
        "demo/swarm/physics/construction-full-v10/stock.json",
        "demo/swarm/assets/construction-full-worksite-v11/scene-package.json",
        "demo/swarm/assets/construction-full-worksite-v11/native-visuals.json",
        "demo/swarm/assets/construction-full-worksite-v11/native-fixed-visuals.json",
        "demo/swarm/assets/construction-full-worksite-v11/light-probes.json",
        "demo/swarm/assets/construction-full-worksite-v11/navigation.json",
        "demo/swarm/physics/construction-full-v11/battery.json",
        "demo/swarm/physics/construction-full-v11/charging.json",
        "demo/swarm/physics/construction-full-v11/energy.json",
        "demo/swarm/physics/construction-full-v11/manifest.json",
        "demo/swarm/physics/construction-full-v11/profile.json",
        "demo/swarm/physics/construction-full-v11/routes.json",
        "demo/swarm/physics/construction-full-v11/stock.json",
        "demo/swarm/assets/construction-full-worksite-v12/scene-package.json",
        "demo/swarm/assets/construction-full-worksite-v12/native-visuals.json",
        "demo/swarm/assets/construction-full-worksite-v12/native-fixed-visuals.json",
        "demo/swarm/assets/construction-full-worksite-v12/light-probes.json",
        "demo/swarm/assets/construction-full-worksite-v12/navigation.json",
        "demo/swarm/physics/construction-full-v12/battery.json",
        "demo/swarm/physics/construction-full-v12/charging.json",
        "demo/swarm/physics/construction-full-v12/energy.json",
        "demo/swarm/physics/construction-full-v12/manifest.json",
        "demo/swarm/physics/construction-full-v12/profile.json",
        "demo/swarm/physics/construction-full-v12/routes.json",
        "demo/swarm/physics/construction-full-v12/stock.json",
        "demo/swarm/assets/construction-carrier-worksite-v2/light-probes.json",
        "demo/swarm/assets/construction-carrier-worksite-v2/native-fixed-visuals.json",
        "demo/swarm/assets/construction-carrier-worksite-v2/native-visuals.json",
        "demo/swarm/assets/construction-carrier-worksite-v2/navigation.json",
        "demo/swarm/assets/construction-carrier-worksite-v2/scene-package.json",
        "demo/swarm/assets/construction-carrier-worksite-v3/light-probes.json",
        "demo/swarm/assets/construction-carrier-worksite-v3/native-fixed-visuals.json",
        "demo/swarm/assets/construction-carrier-worksite-v3/native-visuals.json",
        "demo/swarm/assets/construction-carrier-worksite-v3/navigation.json",
        "demo/swarm/assets/construction-carrier-worksite-v3/scene-package.json",
        "demo/swarm/physics/construction-carrier-v2/battery.json",
        "demo/swarm/physics/construction-carrier-v2/carrier.json",
        "demo/swarm/physics/construction-carrier-v2/charging.json",
        "demo/swarm/physics/construction-carrier-v2/energy.json",
        "demo/swarm/physics/construction-carrier-v2/floor-targets.json",
        "demo/swarm/physics/construction-carrier-v2/manifest.json",
        "demo/swarm/physics/construction-carrier-v2/profile.json",
        "demo/swarm/physics/construction-carrier-v2/stock.json",
        "demo/swarm/physics/construction-carrier-v3/battery.json",
        "demo/swarm/physics/construction-carrier-v3/carrier.json",
        "demo/swarm/physics/construction-carrier-v3/charging.json",
        "demo/swarm/physics/construction-carrier-v3/energy.json",
        "demo/swarm/physics/construction-carrier-v3/floor-targets.json",
        "demo/swarm/physics/construction-carrier-v3/manifest.json",
        "demo/swarm/physics/construction-carrier-v3/profile.json",
        "demo/swarm/physics/construction-carrier-v3/stock.json",
        "demo/swarm/physics/construction-carrier-v3/pickup-trajectory.json",
        "demo/swarm/assets/construction-full-worksite-v13/scene-package.json",
        "demo/swarm/assets/construction-full-worksite-v13/native-visuals.json",
        "demo/swarm/assets/construction-full-worksite-v13/native-fixed-visuals.json",
        "demo/swarm/assets/construction-full-worksite-v13/light-probes.json",
        "demo/swarm/assets/construction-full-worksite-v13/navigation.json",
        "demo/swarm/physics/construction-full-v13/battery.json",
        "demo/swarm/physics/construction-full-v13/charging.json",
        "demo/swarm/physics/construction-full-v13/energy.json",
        "demo/swarm/physics/construction-full-v13/manifest.json",
        "demo/swarm/physics/construction-full-v13/profile.json",
        "demo/swarm/physics/construction-full-v13/routes.json",
        "demo/swarm/physics/construction-full-v13/stock.json",
        "demo/swarm/assets/construction-full-worksite-v15/scene-package.json",
        "demo/swarm/assets/construction-full-worksite-v15/native-visuals.json",
        "demo/swarm/assets/construction-full-worksite-v15/native-fixed-visuals.json",
        "demo/swarm/assets/construction-full-worksite-v15/light-probes.json",
        "demo/swarm/assets/construction-full-worksite-v15/navigation.json",
        "demo/swarm/physics/construction-full-v15/battery.json",
        "demo/swarm/physics/construction-full-v15/charging.json",
        "demo/swarm/physics/construction-full-v15/energy.json",
        "demo/swarm/physics/construction-full-v15/manifest.json",
        "demo/swarm/physics/construction-full-v15/profile.json",
        "demo/swarm/physics/construction-full-v15/routes.json",
        "demo/swarm/physics/construction-full-v15/stock.json",
        "demo/swarm/assets/construction-full-worksite-carrier-v1/light-probes.json",
        "demo/swarm/assets/construction-full-worksite-carrier-v2/light-probes.json",
        "demo/swarm/assets/construction-full-worksite-carrier-v3/light-probes.json",
        "demo/swarm/assets/construction-full-worksite-carrier-v4/light-probes.json",
        "demo/swarm/assets/construction-full-worksite-carrier-v1/native-fixed-visuals.json",
        "demo/swarm/assets/construction-full-worksite-carrier-v2/native-fixed-visuals.json",
        "demo/swarm/assets/construction-full-worksite-carrier-v3/native-fixed-visuals.json",
        "demo/swarm/assets/construction-full-worksite-carrier-v4/native-fixed-visuals.json",
        "demo/swarm/assets/construction-full-worksite-carrier-v1/native-visuals.json",
        "demo/swarm/assets/construction-full-worksite-carrier-v2/native-visuals.json",
        "demo/swarm/assets/construction-full-worksite-carrier-v3/native-visuals.json",
        "demo/swarm/assets/construction-full-worksite-carrier-v4/native-visuals.json",
        "demo/swarm/assets/construction-full-worksite-carrier-v1/navigation.json",
        "demo/swarm/assets/construction-full-worksite-carrier-v2/navigation.json",
        "demo/swarm/assets/construction-full-worksite-carrier-v3/navigation.json",
        "demo/swarm/assets/construction-full-worksite-carrier-v4/navigation.json",
        "demo/swarm/assets/construction-full-worksite-carrier-v1/scene-package.json",
        "demo/swarm/assets/construction-full-worksite-carrier-v2/scene-package.json",
        "demo/swarm/assets/construction-full-worksite-carrier-v3/scene-package.json",
        "demo/swarm/assets/construction-full-worksite-carrier-v4/scene-package.json",
        "demo/swarm/physics/construction-full-carrier-v1/battery.json",
        "demo/swarm/physics/construction-full-carrier-v2/battery.json",
        "demo/swarm/physics/construction-full-carrier-v3/battery.json",
        "demo/swarm/physics/construction-full-carrier-v4/battery.json",
        "demo/swarm/physics/construction-full-carrier-v1/carrier.json",
        "demo/swarm/physics/construction-full-carrier-v2/carrier.json",
        "demo/swarm/physics/construction-full-carrier-v3/carrier.json",
        "demo/swarm/physics/construction-full-carrier-v4/carrier.json",
        "demo/swarm/physics/construction-full-carrier-v1/charging.json",
        "demo/swarm/physics/construction-full-carrier-v2/charging.json",
        "demo/swarm/physics/construction-full-carrier-v3/charging.json",
        "demo/swarm/physics/construction-full-carrier-v4/charging.json",
        "demo/swarm/physics/construction-full-carrier-v1/energy.json",
        "demo/swarm/physics/construction-full-carrier-v2/energy.json",
        "demo/swarm/physics/construction-full-carrier-v3/energy.json",
        "demo/swarm/physics/construction-full-carrier-v4/energy.json",
        "demo/swarm/physics/construction-full-carrier-v1/floor-targets.json",
        "demo/swarm/physics/construction-full-carrier-v2/floor-targets.json",
        "demo/swarm/physics/construction-full-carrier-v3/floor-targets.json",
        "demo/swarm/physics/construction-full-carrier-v4/floor-targets.json",
        "demo/swarm/physics/construction-full-carrier-v1/manifest.json",
        "demo/swarm/physics/construction-full-carrier-v2/manifest.json",
        "demo/swarm/physics/construction-full-carrier-v3/manifest.json",
        "demo/swarm/physics/construction-full-carrier-v4/manifest.json",
        "demo/swarm/physics/construction-full-carrier-v1/profile.json",
        "demo/swarm/physics/construction-full-carrier-v2/profile.json",
        "demo/swarm/physics/construction-full-carrier-v3/profile.json",
        "demo/swarm/physics/construction-full-carrier-v4/profile.json",
        "demo/swarm/physics/construction-full-carrier-v1/routes.json",
        "demo/swarm/physics/construction-full-carrier-v2/routes.json",
        "demo/swarm/physics/construction-full-carrier-v3/routes.json",
        "demo/swarm/physics/construction-full-carrier-v4/routes.json",
        "demo/swarm/physics/construction-full-carrier-v1/stock.json",
        "demo/swarm/physics/construction-full-carrier-v2/stock.json",
        "demo/swarm/physics/construction-full-carrier-v3/stock.json",
        "demo/swarm/physics/construction-full-carrier-v4/stock.json",
        "demo/swarm/assets/construction-full-worksite-v16/scene-package.json",
        "demo/swarm/assets/construction-full-worksite-v16/native-visuals.json",
        "demo/swarm/assets/construction-full-worksite-v16/native-fixed-visuals.json",
        "demo/swarm/assets/construction-full-worksite-v16/light-probes.json",
        "demo/swarm/assets/construction-full-worksite-v16/navigation.json",
        "demo/swarm/physics/construction-full-v16/battery.json",
        "demo/swarm/physics/construction-full-v16/charging.json",
        "demo/swarm/physics/construction-full-v16/energy.json",
        "demo/swarm/physics/construction-full-v16/manifest.json",
        "demo/swarm/physics/construction-full-v16/profile.json",
        "demo/swarm/physics/construction-full-v16/routes.json",
        "demo/swarm/physics/construction-full-v16/stock.json",
        "demo/swarm/assets/construction-full-worksite-v17/scene-package.json",
        "demo/swarm/assets/construction-full-worksite-v18/scene-package.json",
        "demo/swarm/assets/construction-full-worksite-v19/scene-package.json",
        "demo/swarm/assets/construction-full-worksite-v20/scene-package.json",
        "demo/swarm/assets/construction-full-worksite-v17/native-visuals.json",
        "demo/swarm/assets/construction-full-worksite-v18/native-visuals.json",
        "demo/swarm/assets/construction-full-worksite-v19/native-visuals.json",
        "demo/swarm/assets/construction-full-worksite-v20/native-visuals.json",
        "demo/swarm/assets/construction-full-worksite-v17/native-fixed-visuals.json",
        "demo/swarm/assets/construction-full-worksite-v18/native-fixed-visuals.json",
        "demo/swarm/assets/construction-full-worksite-v19/native-fixed-visuals.json",
        "demo/swarm/assets/construction-full-worksite-v20/native-fixed-visuals.json",
        "demo/swarm/assets/construction-full-worksite-v17/light-probes.json",
        "demo/swarm/assets/construction-full-worksite-v18/light-probes.json",
        "demo/swarm/assets/construction-full-worksite-v19/light-probes.json",
        "demo/swarm/assets/construction-full-worksite-v20/light-probes.json",
        "demo/swarm/assets/construction-full-worksite-v17/navigation.json",
        "demo/swarm/assets/construction-full-worksite-v18/navigation.json",
        "demo/swarm/assets/construction-full-worksite-v19/navigation.json",
        "demo/swarm/assets/construction-full-worksite-v20/navigation.json",
        "demo/swarm/physics/construction-full-v17/battery.json",
        "demo/swarm/physics/construction-full-v18/battery.json",
        "demo/swarm/physics/construction-full-v19/battery.json",
        "demo/swarm/physics/construction-full-v20/battery.json",
        "demo/swarm/physics/construction-full-v17/charging.json",
        "demo/swarm/physics/construction-full-v18/charging.json",
        "demo/swarm/physics/construction-full-v19/charging.json",
        "demo/swarm/physics/construction-full-v20/charging.json",
        "demo/swarm/physics/construction-full-v17/energy.json",
        "demo/swarm/physics/construction-full-v18/energy.json",
        "demo/swarm/physics/construction-full-v19/energy.json",
        "demo/swarm/physics/construction-full-v20/energy.json",
        "demo/swarm/physics/construction-full-v17/manifest.json",
        "demo/swarm/physics/construction-full-v18/manifest.json",
        "demo/swarm/physics/construction-full-v19/manifest.json",
        "demo/swarm/physics/construction-full-v20/manifest.json",
        "demo/swarm/physics/construction-full-v17/profile.json",
        "demo/swarm/physics/construction-full-v18/profile.json",
        "demo/swarm/physics/construction-full-v19/profile.json",
        "demo/swarm/physics/construction-full-v20/profile.json",
        "demo/swarm/physics/construction-full-v17/routes.json",
        "demo/swarm/physics/construction-full-v18/routes.json",
        "demo/swarm/physics/construction-full-v19/routes.json",
        "demo/swarm/physics/construction-full-v20/routes.json",
        "demo/swarm/physics/construction-full-v17/stock.json",
        "demo/swarm/physics/construction-full-v18/stock.json",
        "demo/swarm/physics/construction-full-v19/stock.json",
        "demo/swarm/physics/construction-full-v20/stock.json",
        "demo/swarm/assets/construction-full-worksite-v14/scene-package.json",
        "demo/swarm/assets/construction-full-worksite-v14/native-visuals.json",
        "demo/swarm/assets/construction-full-worksite-v14/native-fixed-visuals.json",
        "demo/swarm/assets/construction-full-worksite-v14/light-probes.json",
        "demo/swarm/assets/construction-full-worksite-v14/navigation.json",
        "demo/swarm/physics/construction-full-v14/battery.json",
        "demo/swarm/physics/construction-full-v14/charging.json",
        "demo/swarm/physics/construction-full-v14/energy.json",
        "demo/swarm/physics/construction-full-v14/manifest.json",
        "demo/swarm/physics/construction-full-v14/profile.json",
        "demo/swarm/physics/construction-full-v14/routes.json",
        "demo/swarm/physics/construction-full-v14/stock.json",
        "demo/swarm/physics/construction-v1/profile.json",
        "demo/swarm/physics/construction-v1/stock.json",
        "demo/swarm/physics/qualification-evidence.json",
        "demo/swarm/robots/g1-visuals.json",
    }
)


def immutable_source_paths() -> set[str]:
    """Preserve exact imported planning artifacts only after verifying original bytes."""
    imports = (
        (
            "docs/campaigns/persistent-memory/sources/",
            "MANIFEST.json",
            "c22584dcd6237d2210060b3bcd764d1903e9c144b48dbba16737e0044fa5a146",
            "name",
        ),
        (
            "docs/campaigns/swarm-demo/",
            "source-v1-import.json",
            "16196ec0acf75e59608be94db407a8646bef53cbe4ca653c7658c6de8c9e3160",
            "path",
        ),
    )
    paths = set()
    for prefix, manifest_name, expected, name_key in imports:
        directory = ROOT / prefix
        manifest = directory / manifest_name
        if any(
            path.is_symlink() for path in (manifest, *manifest.parents) if path.is_relative_to(ROOT)
        ):
            raise RuntimeError("immutable campaign sources must not be symlinks")
        wire = manifest.read_bytes()
        if hashlib.sha256(wire).hexdigest() != expected:
            raise RuntimeError(f"immutable campaign manifest digest mismatch: {manifest}")
        paths.add(prefix + manifest_name)
        for entry in json.loads(wire)["files"]:
            name = entry[name_key]
            if Path(name).is_absolute() or ".." in Path(name).parts:
                raise RuntimeError(f"immutable campaign source escapes its directory: {name}")
            path = directory / name
            if any(
                part.is_symlink() for part in (path, *path.parents) if part.is_relative_to(ROOT)
            ):
                raise RuntimeError(f"immutable campaign source is a symlink: {path}")
            wire = path.read_bytes()
            if len(wire) != entry["bytes"] or hashlib.sha256(wire).hexdigest() != entry["sha256"]:
                raise RuntimeError(f"immutable campaign source digest/size mismatch: {path}")
            paths.add(prefix + name)
    return paths


def git_lines(*arguments: str, check: bool = True) -> list[str]:
    completed = subprocess.run(
        ["git", *arguments],
        cwd=ROOT,
        check=False,
        capture_output=True,
        text=True,
    )
    if check and completed.returncode != 0:
        diagnostic = completed.stderr.strip() or completed.stdout.strip()
        raise RuntimeError(f"git {' '.join(arguments)} failed: {diagnostic}")
    return [line for line in completed.stdout.splitlines() if line]


def comparison_base() -> str:
    requested = os.environ.get("ENGRAM_CI_BASE_REF", "")
    if requested:
        if not COMMIT_SHA.fullmatch(requested):
            raise RuntimeError("ENGRAM_CI_BASE_REF must be a full 40-hex commit SHA")
        base = requested.lower()
        git_lines("cat-file", "-e", f"{base}^{{commit}}")
        ancestor = subprocess.run(
            ["git", "merge-base", "--is-ancestor", base, "HEAD"],
            cwd=ROOT,
            check=False,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        if ancestor.returncode != 0:
            raise RuntimeError(f"ENGRAM_CI_BASE_REF {base} is not an ancestor of HEAD")
        return base
    for reference in ("origin/main", "main", "HEAD"):
        if (
            subprocess.run(
                ["git", "rev-parse", "--verify", "--quiet", f"{reference}^{{commit}}"],
                cwd=ROOT,
                check=False,
                stdout=subprocess.DEVNULL,
            ).returncode
            == 0
        ):
            base = git_lines("merge-base", "HEAD", reference)[0]
            git_lines("cat-file", "-e", f"{base}^{{commit}}")
            return base
    raise RuntimeError("format gate requires a Git comparison commit")


def candidate_paths(base: str | None = None) -> set[str]:
    base = comparison_base() if base is None else base
    paths = set(git_lines("diff", "--name-only", "--diff-filter=ACMR", f"{base}..HEAD"))
    paths.update(git_lines("diff", "--name-only", "--diff-filter=ACMR"))
    paths.update(git_lines("diff", "--cached", "--name-only", "--diff-filter=ACMR"))
    paths.update(git_lines("ls-files", "--others", "--exclude-standard"))
    return {
        path for path in paths if (ROOT / path).is_file() and not path.startswith(EXCLUDED_PREFIXES)
    }


def visible_paths() -> set[str]:
    paths = set(git_lines("ls-files", "--cached", "--others", "--exclude-standard"))
    return {
        path for path in paths if (ROOT / path).is_file() and not path.startswith(EXCLUDED_PREFIXES)
    }


def formatter_inputs(
    all_paths: set[str], changed_paths: set[str]
) -> tuple[list[str], list[str], list[str]]:
    # Exact manifest entries only, never a directory-wide formatter bypass.
    all_paths = all_paths - immutable_source_paths()
    python_paths = sorted(path for path in all_paths if path.endswith(".py"))
    prettier_paths = sorted(
        path
        for path in all_paths
        if Path(path).suffix.lower() in {".js", ".jsx", ".ts", ".tsx"}
        or (path in changed_paths and Path(path).suffix.lower() in {".json", ".yaml", ".yml"})
    )
    prettier_paths = [path for path in prettier_paths if path not in PRETTIER_EXCLUDED_PATHS]
    cpp_paths = sorted(
        path
        for path in all_paths
        if Path(path).suffix.lower() in {".c", ".cc", ".cpp", ".cxx", ".h", ".hh", ".hpp", ".hxx"}
    )
    return python_paths, prettier_paths, cpp_paths


def run(command: list[str]) -> None:
    subprocess.run(command, cwd=ROOT, check=True)


def check_whitespace(base: str) -> None:
    # The committed range is essential on a clean hosted checkout, including
    # for exact-path formatter exclusions. The other two checks preserve local
    # worktree and index coverage before a candidate commit exists.
    run(["git", "diff", "--check", f"{base}..HEAD"])
    run(["git", "diff", "--check"])
    run(["git", "diff", "--cached", "--check"])


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true")
    arguments = parser.parse_args()
    try:
        base = comparison_base()
        changed_paths = candidate_paths(base)
        all_paths = visible_paths()
        python_paths, prettier_paths, cpp_paths = formatter_inputs(all_paths, changed_paths)
        rust_command = ["cargo", "fmt", "--all"]
        if not arguments.write:
            rust_command.append("--check")
        run(rust_command)

        if python_paths:
            ruff_command = ["uv", "run", "--frozen", "--group", "ci", "ruff", "format"]
            if not arguments.write:
                ruff_command.append("--check")
            run([*ruff_command, *python_paths])

        if prettier_paths:
            run(["pnpm", "install", "--frozen-lockfile", "--ignore-scripts"])
            prettier_mode = "--write" if arguments.write else "--check"
            run(["pnpm", "exec", "prettier", prettier_mode, *prettier_paths])

        if cpp_paths:
            clang_mode = ["-i"] if arguments.write else ["--dry-run", "--Werror"]
            run(["uv", "run", "--frozen", "--group", "ci", "clang-format", *clang_mode, *cpp_paths])

        check_whitespace(base)
    except (OSError, RuntimeError, subprocess.CalledProcessError) as error:
        print(f"CI format gate failed: {error}", file=sys.stderr)
        return 1
    mode = "write" if arguments.write else "check"
    print(f"CI candidate format {mode} passed.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
