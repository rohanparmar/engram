"""Own the real database and retain source pins and original public Events."""

import hashlib
import json
from pathlib import Path
import subprocess

from tests.swarm.full_material.run_service import EVIDENCE, ROOT, main


def snapshot():
    paths = subprocess.check_output(["git", "ls-files", "-z"], cwd=ROOT).decode().split("\0")
    return {
        "head": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT).decode().strip(),
        "status": subprocess.check_output(["git", "status", "--porcelain"], cwd=ROOT).decode(),
        "files": {
            path: hashlib.sha256((ROOT / path).read_bytes()).hexdigest()
            for path in paths
            if path and not path.startswith("docs/") and "/evidence/" not in path
        },
    }


if __name__ == "__main__":
    before = snapshot()
    if before["status"]:
        raise RuntimeError("canonical qualification requires a clean fixed source")
    (EVIDENCE / "source-before.json").write_text(json.dumps(before, indent=2) + "\n")
    try:
        main(
            "tests.swarm.full_material.test_canonical_two_parent_service",
            "canonical-two-parent-service",
            release=True,
        )
    finally:
        after = snapshot()
        (EVIDENCE / "source-after.json").write_text(json.dumps(after, indent=2) + "\n")
        binary = ROOT / ".cache/swarm-cargo-target/release/engram-swarm"
        if binary.is_file():
            (EVIDENCE / "binary-sha256.txt").write_text(
                hashlib.sha256(binary.read_bytes()).hexdigest() + "\n"
            )
        if before != after:
            raise RuntimeError("qualification source changed; retain failure provenance")
