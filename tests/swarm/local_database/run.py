"""Canonical login-audit qualification in a disposable owned PostgreSQL cluster."""

import os
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "mission"))
from harness import ROOT, cleanup, run, setup

record = setup()
try:
    # The unchanged general mission harness installs this unaudited test login.
    # Remove only that harness-owned role before testing migration 0042's audit.
    run(
        "remove-harness-login",
        [
            "docker",
            "exec",
            "--interactive",
            record["container"],
            "psql",
            "--no-psqlrc",
            "--username",
            "postgres",
            "--dbname",
            "engram",
            "--set",
            "ON_ERROR_STOP=1",
        ],
        input_bytes=b"REVOKE engram_app FROM swarm_test; DROP ROLE swarm_test;",
    )
    run(
        "local-database",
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
            "swarm_local_database",
            "--",
            "--include-ignored",
            "--test-threads=1",
            "--nocapture",
        ],
        env={
            **os.environ,
            "ENGRAM_SWARM_TEST_ADMIN_URL": f"postgresql://postgres:postgres@127.0.0.1:{record['port']}/engram",
        },
    )
finally:
    cleanup(record)
