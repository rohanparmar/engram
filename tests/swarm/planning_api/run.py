#!/usr/bin/env python3
"""Qualify native mission HTTP against owned PostgreSQL and actual TCP."""

from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "mission"))
from harness import EVIDENCE, ROOT, cleanup, run, setup


def retain_sources(label):
    paths = [
        "services/inspector-api/src/swarm/mission.rs",
        "services/inspector-api/src/swarm/mission_codec.rs",
        "tests/swarm/planning_api/routes.rs",
        "tests/swarm/planning_api/run.py",
        "services/inspector-api/src/swarm/mission_planning.rs",
        "python/engram_swarm/agents/mission_tools.py",
        "tests/swarm/planning_api/test_tools.py",
        "tools/swarm/generate_http.py",
        "api/swarm-demo-v1.openapi.yaml",
        "Cargo.lock",
        "services/inspector-api/Cargo.toml",
        "proto/compatibility/draft-baselines/0033-swarm-planning-http.binpb",
        "services/hub/src/mission/context.rs",
        "services/hub/src/mission/context_history.rs",
        "services/hub/src/mission/execution.rs",
        "tests/swarm/execution_owner/fixture.rs",
    ]
    sources = {
        "_git": {
            "head": subprocess.check_output(
                ["git", "rev-parse", "HEAD"], cwd=ROOT, text=True
            ).strip(),
            "status": subprocess.check_output(["git", "status", "--short"], cwd=ROOT, text=True),
        }
    }
    for index, path in enumerate(paths):
        data = (ROOT / path).read_bytes()
        sources[path] = {"sha256": hashlib.sha256(data).hexdigest()}
        if index < 9:
            sources[path]["text"] = data.decode()
    (EVIDENCE / f"sources-{label}.json").write_text(json.dumps(sources, indent=2) + "\n")


def main():
    retain_sources("before")
    record = None
    try:
        record = setup()
        environment = {
            **os.environ,
            "CARGO_NET_OFFLINE": "true",
            "ENGRAM_MISE_NO_DOWNLOAD": "1",
            "CARGO_TARGET_DIR": str(ROOT / ".cache/swarm-cargo-target"),
            "CARGO_BUILD_JOBS": "2",
            "ENGRAM_SWARM_TEST_URL": f"postgresql://swarm_test:synthetic-swarm-only@127.0.0.1:{record['port']}/engram",
            "ENGRAM_SWARM_TEST_ADMIN_URL": f"postgresql://postgres:postgres@127.0.0.1:{record['port']}/engram",
        }
        run(
            "planning-api",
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
                "swarm_planning_api",
                "--",
                "--ignored",
                "--nocapture",
                *sys.argv[1:],
            ],
            env=environment,
        )
    finally:
        if record is not None:
            cleanup(record)
        retain_sources("after")


if __name__ == "__main__":
    main()
