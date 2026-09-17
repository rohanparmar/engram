#!/usr/bin/env python3
"""Owned PostgreSQL native manipulation qualification, with retained exact command receipts."""

import os
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tests/swarm/mission"))
from harness import cleanup, run, setup  # noqa: E402

record = setup()
try:
    environment = {
        **os.environ,
        "ENGRAM_SWARM_TEST_URL": f"postgresql://swarm_test:synthetic-swarm-only@127.0.0.1:{record['port']}/engram",
        "ENGRAM_SWARM_TEST_ADMIN_URL": f"postgresql://postgres:postgres@127.0.0.1:{record['port']}/engram",
        "CARGO_TARGET_DIR": str(ROOT / ".cache/swarm-cargo-target"),
        "CARGO_BUILD_JOBS": "2",
        "CARGO_NET_OFFLINE": "true",
    }
    run(
        "native-manipulation",
        [
            str(ROOT / "scripts/mise.sh"),
            "exec",
            "--",
            "cargo",
            "test",
            "--offline",
            "--locked",
            "-p",
            "engram-inspector-api",
            "--test",
            "swarm_native_manipulation",
            "--",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
            *sys.argv[1:],
        ],
        env=environment,
    )
finally:
    cleanup(record)
