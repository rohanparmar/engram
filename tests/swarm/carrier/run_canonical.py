"""Reuse the owned database, original Event export and release build for carrier proof."""

import hashlib
import json
import os
from pathlib import Path
import subprocess

from tests.swarm.full_material.run_service import main

ROOT = Path(__file__).resolve().parents[3]


def snapshot(name):
    evidence = Path(os.environ["ENGRAM_SWARM_EVIDENCE_DIR"])
    evidence.mkdir(parents=True, exist_ok=True)
    paths = subprocess.check_output(
        [
            "git",
            "ls-files",
            "python/engram_swarm",
            "services/hub",
            "services/inspector-api",
            "tests/swarm/carrier",
            "tools/swarm",
            "proto/engram/demo",
            "gen/python/engram/demo",
            "gen/rust",
            "config/schemas",
            "tests/swarm/full_material/run_service.py",
            "tests/swarm/mission/harness.py",
            "Cargo.toml",
            "Cargo.lock",
            "demo/swarm/physics/construction-carrier-v3",
            "demo/swarm/assets/construction-carrier-worksite-v3",
        ],
        cwd=ROOT,
        text=True,
    ).splitlines()
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / ".cache/native-target"))
    binary = target / "release/engram-swarm"
    value = {
        "head": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
        "status": subprocess.check_output(["git", "status", "--short"], cwd=ROOT, text=True),
        "sources": {p: hashlib.sha256((ROOT / p).read_bytes()).hexdigest() for p in paths},
        "binary_sha256": hashlib.sha256(binary.read_bytes()).hexdigest()
        if binary.exists()
        else None,
    }
    (evidence / name).write_text(json.dumps(value, indent=2) + "\n")


if __name__ == "__main__":
    snapshot("before.json")
    try:
        main("tests.swarm.carrier.test_canonical", "canonical-carrier", release=True)
    finally:
        snapshot("after.json")
