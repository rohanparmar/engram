#!/usr/bin/env python3
"""Prove the version conformance gate detects a duplicated-pin mismatch."""

import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile


ROOT = Path(__file__).resolve().parents[1]
FILES = (
    ".node-version",
    ".python-version",
    "Cargo.lock",
    "buf.gen.yaml",
    "buf.yaml",
    "mise.lock",
    "mise.toml",
    "package.json",
    "pnpm-lock.yaml",
    "pyproject.toml",
    "rust-toolchain.toml",
    "uv.lock",
    "versions.lock",
    ".devcontainer/Dockerfile",
    "scripts/bootstrap.sh",
    "scripts/ci_language_tests.sh",
    "scripts/mise.sh",
)


def run_probe(probe_root: Path) -> subprocess.CompletedProcess[str]:
    environment = os.environ.copy()
    environment["ENGRAM_CONFORMANCE_ROOT"] = str(probe_root)
    return subprocess.run(
        [sys.executable, str(ROOT / "tests/toolchain_conformance.py")],
        check=False,
        capture_output=True,
        text=True,
        env=environment,
    )


def main() -> int:
    with tempfile.TemporaryDirectory(prefix="engram-toolchain-conformance-") as temporary:
        probe_root = Path(temporary)
        for relative in FILES:
            destination = probe_root / relative
            destination.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(ROOT / relative, destination)

        baseline = run_probe(probe_root)
        if baseline.returncode != 0:
            raise AssertionError(f"valid fixture failed: {baseline.stderr}")

        (probe_root / ".node-version").write_text("0.0.0\n")
        drift = run_probe(probe_root)
        if drift.returncode == 0 or ".node-version" not in drift.stderr:
            raise AssertionError("duplicated Node pin mismatch was not rejected")

    print("Toolchain conformance negative fixture passed.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
