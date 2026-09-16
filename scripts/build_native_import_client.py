#!/usr/bin/env python3
"""Stage canonical import-client bytes and build with the pinned standard backend."""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[1]
MODULES = (
    "__init__.py",
    "version.py",
    "homewalk_demo.py",
    "homewalk_operations.py",
    "homewalk_ingest.py",
    "homewalk_source_import.py",
    "homewalk_client.py",
    "homewalk_identity_client.py",
    "homewalk_client_cli.py",
    "homewalk_source_evidence_client.py",
    "homewalk_source_evidence_cli.py",
    "crypto.py",
    "homewalk_review_inputs.py",
    "homewalk_image_teaching.py",
    "homewalk_image_teaching_client.py",
    "homewalk_image_correction.py",
    "homewalk_image_correction_client.py",
    "homewalk_image_identity.py",
    "homewalk_image_identity_client.py",
    "homewalk_memory_cli.py",
)


def stage_project(root: Path, destination: Path) -> None:
    """Create a new external, self-contained source project; never overwrite."""
    root = root.resolve(strict=True)
    destination = destination.resolve()
    if destination.is_relative_to(root):
        raise ValueError("package destination must be outside the repository")
    if destination.exists():
        raise FileExistsError(destination)
    sources = [(Path("python/engram") / name, Path("src/engram") / name) for name in MODULES]
    sources.append(
        (
            Path("config/event-integrity/draft-m1-002-profile.json"),
            Path("src/engram/draft-m1-002-profile.json"),
        )
    )
    bindings = root / "gen/python/engram/v1"
    for pattern in ("*_pb2.py", "*.pyi"):
        sources.extend(
            (path.relative_to(root), Path("src/engram/v1") / path.name)
            for path in sorted(bindings.glob(pattern))
        )
    if not any(path.name == "homewalk_ingest_pb2.py" for path, _ in sources):
        raise FileNotFoundError("canonical native import protobuf bindings are missing")
    sources.extend((Path(name), Path(name)) for name in ("LICENSE", "NOTICE"))
    sources.extend(
        (Path("sdk/python/native-import") / name, Path(name))
        for name in ("pyproject.toml", "README.md")
    )
    bodies = []
    for source, target in sources:
        path = root / source
        if path.is_symlink() or not path.resolve(strict=True).is_relative_to(root):
            raise ValueError("canonical package sources must remain inside the repository")
        bodies.append((source, target, path.read_bytes()))
    commit = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=root, text=True).strip()
    dirty = bool(subprocess.check_output(["git", "status", "--porcelain"], cwd=root))
    destination.mkdir(parents=True, exist_ok=False)
    entries = []
    for source, target, body in bodies:
        output = destination / target
        output.parent.mkdir(parents=True, exist_ok=True)
        output.write_bytes(body)
        entries.append(
            {
                "source": source.as_posix(),
                "destination": target.as_posix(),
                "bytes": len(body),
                "sha256": hashlib.sha256(body).hexdigest(),
            }
        )
    provenance = {
        "contract_version": "engram.native-import-package/v1",
        "source_commit": commit,
        "source_dirty": dirty,
        "scope": "Exact selected source bytes; Git status sampled before staging, not continuously.",
        "files": entries,
    }
    (destination / "src/engram/native_import_provenance.json").write_text(
        json.dumps(provenance, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", required=True, type=Path, help="new external output directory")
    parser.add_argument("--uv", default="uv", help="path to installed pinned uv 0.12.1")
    args = parser.parse_args()
    executable = shutil.which(args.uv)
    if executable is None:
        parser.error("installed uv 0.12.1 is required")
    version = subprocess.check_output([executable, "--version"], text=True).split()
    if version[:2] != ["uv", "0.12.1"]:
        parser.error("uv must be exactly 0.12.1")
    output = args.output.resolve()
    if output.exists() or output.is_relative_to(ROOT):
        parser.error("output must be a new directory outside the repository")
    stage_project(ROOT, output / "source")
    subprocess.run(
        [
            executable,
            "build",
            "--offline",
            "--no-config",
            "--project",
            str(output / "source"),
            "--out-dir",
            str(output / "dist"),
        ],
        check=True,
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
