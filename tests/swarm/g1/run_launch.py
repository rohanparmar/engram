"""Exercise the production launcher against an owned native world and database."""

import os
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "mission"))
from harness import ROOT, cleanup, run, setup

record = setup()
try:
    environment = {
        **os.environ,
        "PYTHONPATH": f"{ROOT}:{ROOT / 'python'}:{ROOT / 'gen/python'}",
        "ENGRAM_SWARM_TEST_URL": f"postgresql://swarm_test:synthetic-swarm-only@127.0.0.1:{record['port']}/engram",
        "ENGRAM_SWARM_TEST_ADMIN_URL": f"postgresql://postgres:postgres@127.0.0.1:{record['port']}/engram",
        "ENGRAM_SWARM_TEST_UI_ROOT": os.environ["ENGRAM_SWARM_TEST_UI_ROOT"],
        "ENGRAM_SWARM_LAUNCH_BINARY": str(ROOT / ".cache/swarm-cargo-target/debug/engram-swarm"),
    }
    run(
        "launcher",
        [
            str(ROOT / ".venv/bin/python"),
            "-B",
            "-m",
            "unittest",
            "discover",
            "-s",
            "tests/swarm/g1",
            "-p",
            "test_launch.py",
            "-v",
        ],
        env=environment,
    )
finally:
    cleanup(record)
