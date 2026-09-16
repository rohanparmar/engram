#!/usr/bin/env python3
"""Build and exercise the initial contract slice; never download or skip a runtime."""

from __future__ import annotations

import os
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[3]


def main():
    python = ROOT / ".venv/bin/python"
    if not python.is_file():
        raise SystemExit("DEPENDENCY_FAILED: run explicit pinned setup first (.venv missing)")
    environment = {
        **os.environ,
        "PYTHONDONTWRITEBYTECODE": "1",
        "CARGO_NET_OFFLINE": "true",
        "CARGO_TARGET_DIR": str(ROOT / ".cache/swarm-cargo-target"),
        "COREPACK_ENABLE_NETWORK": "0",
        "UV_OFFLINE": "1",
        "ENGRAM_MISE_NO_DOWNLOAD": "1",
    }
    cache = ROOT / ".cache/swarm-cpp-deps"
    build = ROOT / ".cache/swarm-cpp-build"
    commands = [
        [
            str(python),
            "tests/conformance/fetch_cpp_dependencies.py",
            "--lock",
            "tests/conformance/cpp/dependencies.lock.json",
            "--cache",
            str(cache),
            "--offline",
        ],
        ["cargo", "build", "--locked", "-p", "engram-golden-conformance", "--bin", "swarm_wire"],
        [
            "cmake",
            "-S",
            ".",
            "-B",
            str(build),
            "-DENGRAM_BUILD_GOLDEN_CONFORMANCE=ON",
            "-DCMAKE_BUILD_TYPE=Debug",
            f"-DENGRAM_CPP_DEPENDENCY_ROOT={cache / 'sources'}",
        ],
        ["cmake", "--build", str(build), "--target", "engram_swarm_wire", "--parallel", "4"],
        ["pnpm", "--offline", "install", "--frozen-lockfile", "--ignore-scripts"],
        ["pnpm", "--filter", "@engram/golden-conformance", "run", "check"],
        [
            str(python),
            "-m",
            "unittest",
            "discover",
            "-s",
            "tests/swarm/contracts",
            "-p",
            "test_*.py",
            "-v",
        ],
    ]
    for command in commands:
        print("RUN:", " ".join(command), flush=True)
        result = subprocess.run(
            [str(ROOT / "scripts/mise.sh"), "exec", "--", *command],
            cwd=ROOT,
            env=environment,
            check=False,
        )
        if result.returncode:
            return result.returncode
    print("SW-01 initial contract slice PASS; runtime provisioning and campaign acceptance NOT_RUN")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
