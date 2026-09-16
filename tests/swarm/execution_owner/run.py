#!/usr/bin/env python3
"""Actual execution owner checks in an owned, offline PostgreSQL instance."""

from __future__ import annotations

import os
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "mission"))
from harness import ROOT, run, setup

record = setup()
environment = {
    **os.environ,
    "CARGO_NET_OFFLINE": "true",
    "UV_OFFLINE": "1",
    "COREPACK_ENABLE_NETWORK": "0",
    "ENGRAM_MISE_NO_DOWNLOAD": "1",
    "ENGRAM_CONFORMANCE_OFFLINE": "1",
    "PYTHONDONTWRITEBYTECODE": "1",
    "CARGO_TARGET_DIR": str(ROOT / ".cache/swarm-cargo-target"),
    "CARGO_BUILD_JOBS": "2",
    "ENGRAM_SWARM_TEST_URL": f"postgresql://swarm_test:synthetic-swarm-only@127.0.0.1:{record['port']}/engram",
    "ENGRAM_SWARM_TEST_ADMIN_URL": f"postgresql://postgres:postgres@127.0.0.1:{record['port']}/engram",
}
try:
    run(
        "owner",
        [
            str(ROOT / "scripts/mise.sh"),
            "exec",
            "--",
            "cargo",
            "test",
            "--offline",
            "--locked",
            "-p",
            "engram-hub",
            "--test",
            "swarm_execution",
            "--",
            "--ignored",
            "--nocapture",
            "--skip",
            "execution_process",
            *sys.argv[1:],
        ],
        env=environment,
    )
finally:
    owned = run(
        "owner-check",
        [
            "docker",
            "inspect",
            "--format",
            '{{index .Config.Labels "org.engram.swarm-mission"}}',
            record["container"],
        ],
    )
    if owned.stdout.decode().strip() != record["owner"]:
        raise RuntimeError("owned execution database identity changed")
    run("cleanup", ["docker", "rm", "--force", "--volumes", record["container"]])
